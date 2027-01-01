//! Tests of the whole form: its bytes (`forms`, `golden`), the encoder's rules one by one
//! (`encoder`), what is never told (`hidden`, `any_rock`, and `anti_xray` with a server that
//! fakes blocks) and what the sky shows all the same (`sky`), what a viewer refuses (`viewer`), what a hostile server can't do (`hostile`),
//! how much goes out (`budget`), and any order of events (`story`). `world` is the bot's world
//! they tell.

mod anti_xray;
mod any_rock;
mod budget;
mod encoder;
mod forms;
mod golden;
mod hidden;
mod hostile;
mod looking;
mod sky;
mod story;
mod viewer;
mod world;
