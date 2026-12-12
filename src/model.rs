pub struct Game {
    pub id: String,
    pub title: String,
    pub source: SourceKind,
    pub launch_args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SourceKind {
    Steam,
    Lutris,
    Heroic,
}

pub trait GameSource {
    fn scan(&self) -> Vec<Game>;
}
