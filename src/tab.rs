use std::path::PathBuf;

pub struct Tab {
    pub id: usize,
    pub title: String,
    pub content: String,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub bookmarks: Vec<usize>,
}

impl Tab {
    pub fn new(id: usize) -> Self {
        Self {
            id,
            title: format!("Untitled {id}"),
            content: String::new(),
            path: None,
            dirty: false,
            bookmarks: Vec::new(),
        }
    }

    pub fn refresh_title(&mut self) {
        if self.path.is_some() {
            return;
        }
        let first = self.content.lines().next().unwrap_or("").trim();
        self.title = if first.is_empty() {
            format!("Untitled {}", self.id)
        } else {
            first.chars().take(22).collect()
        };
    }
}
