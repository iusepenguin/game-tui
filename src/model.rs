pub struct Game {
    pub id: String,
    pub title: String,
    pub source: SourceKind,
    pub launch_args: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum SourceKind {
    Steam,
    Lutris,
    Heroic,
}
