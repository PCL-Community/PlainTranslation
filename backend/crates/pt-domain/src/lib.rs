pub mod crypto;
pub mod git;
pub mod locale;
pub mod rules;
pub mod text;
pub mod voting;

pub use uuid::Uuid;

pub fn new_id() -> Uuid {
    Uuid::now_v7()
}
