//! The time in the world: which question is asked when, anew in each world the bot is put into, and
//! whether there's a menu trial.

use std::time::Duration;

use tokio::time::Instant;

use crate::{
    args::{Trial, Visit},
    summary::{Answer, How, Menu, Questions},
    translator::Order,
    visit::{Shared, alive},
};

/// How a wait ended, but for the session's end, which is an error.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    /// What was waited for is there, or didn't come in time.
    On,
    /// The bot was put into another world.
    Moved,
    /// The stay is over.
    Over,
}

/// When the menu trial may begin: a server's own greetings are over by then.
const TRIAL_AFTER: Duration = Duration::from_secs(26);
const NO_TRIAL: &str = "the server didn't answer the plugin's last question, and on such a server the first click only closes the menu";

/// What a stay does to the world outside.
pub trait Act {
    async fn send(&self, order: Order) -> Result<(), String>;
    /// The menu trial itself (`menu`).
    async fn trial(&self, wanted: &Trial);
}

struct Stay<'a, A> {
    shared: &'a Shared,
    act: &'a A,
    end: Instant,
}

impl<A: Act> Stay<'_, A> {
    fn questions<T>(&self, with: impl FnOnce(&Questions) -> T) -> T {
        self.shared.found(|found| with(&found.questions))
    }

    /// Waits until `done` says so, for `within` at most, and less when the bot is put out of `world`.
    async fn wait(
        &self,
        world: usize,
        within: Duration,
        done: impl Fn(&Questions) -> bool,
    ) -> Result<Then, String> {
        let within = within.min(self.end.saturating_duration_since(Instant::now()));
        self.shared
            .until_asked(within, |questions| {
                questions.moves() != world || done(questions)
            })
            .await;
        alive(self.shared).await?;
        Ok(if self.questions(Questions::moves) != world {
            Then::Moved
        } else if Instant::now() >= self.end {
            Then::Over
        } else {
            Then::On
        })
    }

    /// The questions in one world. The plugin asks the first by itself, two seconds after the server
    /// has named its view distance or one after a move, and gives up five seconds later.
    async fn ask(&self, world: usize) -> Result<Then, String> {
        let log = &self.shared.log;
        let ended = |count: usize| {
            move |questions: &Questions| {
                questions.now.asked.len() > count && questions.now.answer() != Answer::Unclear
            }
        };
        let mut then = self.wait(world, Duration::from_secs(12), ended(0)).await?;
        if then != Then::On {
            return Ok(then);
        }
        let mut answer = self.questions(|questions| questions.now.answer());
        log.say(match answer {
            Answer::Yes => "The server answers the plugin's question.",
            Answer::No => "The server does NOT answer the plugin's question: now the way in reserve, /geyser statistics.",
            Answer::Unasked | Answer::Unclear => "The plugin couldn't ask its question: now the way in reserve, /geyser statistics.",
        });
        if answer != Answer::Yes {
            self.act.send(Order::Ask).await?;
            then = self
                .wait(world, Duration::from_secs(6), |questions| {
                    !questions.now.statistics.is_empty()
                })
                .await?;
            if then != Then::On {
                return Ok(then);
            }
            let asked = self.questions(|questions| questions.now.asked.len());
            self.act.send(Order::Again).await?;
            then = self
                .wait(world, Duration::from_secs(8), ended(asked))
                .await?;
            answer = self.questions(|questions| questions.now.answer());
            if then != Then::On || answer != Answer::Yes {
                return Ok(then);
            }
        }
        for _ in 0..3 {
            then = self.wait(world, Duration::from_secs(4), |_| false).await?;
            if then != Then::On {
                return Ok(then);
            }
            let asked = self.questions(|questions| questions.now.asked.len());
            self.act.send(Order::Ask).await?;
            then = self
                .wait(world, Duration::from_secs(1), ended(asked))
                .await?;
        }
        Ok(then)
    }
}

/// The whole stay.
pub async fn stay(
    visit: &Visit,
    shared: &Shared,
    joined: Instant,
    act: &impl Act,
) -> Result<(), String> {
    let stay = Stay {
        shared,
        act,
        end: joined + visit.stay,
    };
    let mut wanted = visit.trial.as_ref();
    stay.wait(0, Duration::from_secs(5), |_| false).await?;
    act.send(Order::Commands).await?;
    loop {
        let here = stay.questions(Questions::moves);
        match stay.ask(here).await? {
            Then::On => {}
            Then::Moved => continue,
            Then::Over => return Ok(()),
        }
        if let Some(menu) = wanted {
            let left = (joined + TRIAL_AFTER).saturating_duration_since(Instant::now());
            match stay.wait(here, left, |_| false).await? {
                Then::On => {}
                Then::Moved => continue,
                Then::Over => return Ok(()),
            }
            if stay.questions(|questions| questions.now.answer()) == Answer::Yes {
                wanted = None;
                shared.log.say("The menu trial: some stacks in, and back again. No button is pressed. Don't press Ctrl-C now.");
                act.trial(menu).await;
                alive(shared).await?;
            } else {
                shared
                    .log
                    .say("There's no menu trial: the server didn't answer.");
                shared.found(|found| {
                    found.menu = Some(Menu {
                        how: How::NotBegun(NO_TRIAL),
                        ..Menu::new(menu.stacks)
                    })
                });
            }
        }
        match stay.wait(here, visit.stay, |_| false).await? {
            Then::Moved => shared.log.say("The bot was put into another world, which may be another server: the questions begin anew."),
            _ => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        sync::Arc,
    };

    use super::*;
    use crate::{
        filter::{Line, Said},
        log::Log,
    };

    /// A server that answers the plugin's question or doesn't, and a plugin in front of it.
    struct Rig {
        shared: Arc<Shared>,
        visit: Visit,
        start: Instant,
        answers: Cell<bool>,
        orders: RefCell<Vec<(u64, Order)>>,
        trials: Cell<u32>,
    }

    impl Rig {
        fn new(name: &str, answers: bool, trial: bool) -> Self {
            let out = std::env::temp_dir()
                .join(format!("s7-login-test-{}-stay-{name}", std::process::id()));
            let trial = trial.then(|| Trial {
                command: "/sell".into(),
                stacks: 2,
            });
            let visit = Visit {
                host: "mc.example.com".into(),
                port: 19132,
                stay: Duration::from_secs(120),
                trial,
                keep: false,
                label: true,
            };
            let shared = Shared::new(Log::new(&out, "test").unwrap(), &visit);
            shared.found(|found| {
                (found.joined, found.questions.joined) = (Some(Duration::ZERO), true)
            });
            Self {
                shared,
                visit,
                start: Instant::now(),
                answers: Cell::new(answers),
                orders: RefCell::default(),
                trials: Cell::new(0),
            }
        }

        fn says(&self, said: Said, numbers: &[u64]) {
            let nanos = u64::try_from(self.start.elapsed().as_nanos()).ok();
            let _ = self.shared.take(Line::Plugin {
                said,
                numbers: numbers.to_vec(),
                nanos,
            });
        }

        /// The plugin's own first question in a world, and one by the tool's order.
        async fn asks(&self) {
            self.says(Said::Asks, &[9]);
            if self.answers.get() {
                tokio::time::sleep(Duration::from_millis(60)).await;
                self.says(Said::Answered, &[0, 0, 9]);
            } else {
                tokio::time::sleep(Duration::from_secs(5)).await;
                self.says(Said::NoAnswer, &[]);
            }
        }

        /// The stay, with what happens to the bot meanwhile.
        async fn run(&self, meanwhile: impl AsyncFn(&Self)) -> Result<(), String> {
            tokio::join!(
                stay(&self.visit, &self.shared, self.start, self),
                meanwhile(self)
            )
            .0
        }

        fn orders(&self) -> Vec<Order> {
            self.orders
                .borrow()
                .iter()
                .map(|(_, order)| *order)
                .filter(|order| *order != Order::Commands)
                .collect()
        }

        fn text(&self) -> String {
            self.shared.found(|found| found.write())
        }
    }

    impl Act for Rig {
        async fn send(&self, order: Order) -> Result<(), String> {
            self.orders
                .borrow_mut()
                .push((self.start.elapsed().as_secs(), order));
            match order {
                Order::Ask if self.answers.get() => {
                    self.says(Said::Asks, &[10]);
                    self.says(Said::Answered, &[0, 0, 10]);
                }
                Order::Ask => {
                    self.says(Said::AsksStatistics, &[]);
                    self.says(Said::Statistics, &[]);
                }
                Order::Again => self.asks().await,
                _ => {}
            }
            Ok(())
        }

        async fn trial(&self, _: &Trial) {
            self.trials.set(self.trials.get() + 1);
        }
    }

    async fn joins(rig: &Rig) {
        rig.says(Said::Distance, &[10]);
        tokio::time::sleep(Duration::from_secs(2)).await;
        rig.asks().await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_answers_is_asked_four_times_and_then_the_trial_comes() {
        let rig = Rig::new("yes", true, true);
        assert_eq!(rig.run(joins).await, Ok(()));
        assert_eq!(rig.orders(), [Order::Ask; 3]);
        assert_eq!(rig.trials.get(), 1);
        assert_eq!(rig.start.elapsed().as_secs(), 120);
        assert!(rig.text().contains("**yes**, 4 of 4"), "{}", rig.text());
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_doesnt_answer_gets_no_menu_trial() {
        let rig = Rig::new("no", false, true);
        assert_eq!(rig.run(joins).await, Ok(()));
        assert_eq!(rig.orders(), [Order::Ask, Order::Again]);
        assert_eq!(rig.trials.get(), 0, "its command would have gone out");
        let text = rig.text();
        assert!(
            text.contains("**no**") && text.contains("It wasn't begun: the server didn't answer"),
            "{text}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_names_no_distance_gets_no_menu_trial_either() {
        let rig = Rig::new("unasked", false, true);
        assert_eq!(rig.run(async |_| {}).await, Ok(()));
        assert_eq!(rig.trials.get(), 0);
        assert!(
            rig.text()
                .contains("It wasn't begun: the server didn't answer"),
            "{}",
            rig.text()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_questions_begin_anew_in_another_world() {
        let rig = Rig::new("moved", true, true);
        let meanwhile = async |rig: &Rig| {
            joins(rig).await;
            tokio::time::sleep(Duration::from_secs(8)).await;
            rig.answers.set(false);
            rig.says(Said::World, &[]);
            tokio::time::sleep(Duration::from_secs(1)).await;
            rig.asks().await;
        };
        assert_eq!(rig.run(meanwhile).await, Ok(()));
        assert_eq!(
            rig.trials.get(),
            0,
            "the lobby answered, and the server behind it doesn't"
        );
        assert_eq!(rig.orders(), [Order::Ask, Order::Ask, Order::Again]);
        assert!(
            rig.text().contains("**the worlds differ**") && rig.text().contains("asked twice"),
            "{}",
            rig.text()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_move_late_in_the_stay_is_seen_too_and_the_trial_comes_once() {
        let rig = Rig::new("late", true, true);
        let meanwhile = async |rig: &Rig| {
            joins(rig).await;
            tokio::time::sleep(Duration::from_secs(60)).await;
            rig.says(Said::World, &[]);
            tokio::time::sleep(Duration::from_secs(1)).await;
            rig.asks().await;
        };
        assert_eq!(rig.run(meanwhile).await, Ok(()));
        assert_eq!((rig.orders().len(), rig.trials.get()), (6, 1));
        assert!(
            rig.text()
                .contains("**yes**, 4 of 4 questions in the last of the 2 worlds"),
            "{}",
            rig.text()
        );
    }
}
