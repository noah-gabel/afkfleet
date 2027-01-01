//! Tests of the whole form: its bytes (`forms`, `golden`), the encoder's rules one by one
//! (`encoder`), what a viewer refuses (`viewer`), what a hostile server can't do (`hostile`), how
//! much goes out (`budget`), and any order of events (`story`). `world` is the bot's world they
//! tell.

mod budget;
mod encoder;
mod forms;
mod golden;
mod hostile;
mod story;
mod viewer;
mod world;
