//! The texts of `ui/shared/words.slint` as constants, made by `build.rs`: `words::FROM_START`.

include!(concat!(env!("OUT_DIR"), "/words.rs"));

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use tvdash_core::config::DashboardUi;

    use super::ALL;

    /// Everything between quotes on a line, before a comment.
    fn texts(line: &str) -> Vec<(usize, &str)> {
        let line = line.split(" // ").next().unwrap();
        let quotes: Vec<usize> = line.match_indices('"').map(|(i, _)| i).collect();
        quotes.chunks_exact(2).map(|q| (q[0], &line[q[0] + 1..q[1]])).collect()
    }

    /// `text` is a shared one, maybe in another case or with signs like "‹" around it.
    fn is_shared(line: &str, at: usize, text: &str) -> bool {
        let text = text.trim_matches(|c: char| !c.is_alphabetic() && c != '…');
        let Some(word) = ALL.iter().find(|w| w.to_lowercase() == text.to_lowercase()) else { return false };
        // Ids are written small too: only what's drawn counts.
        text != word.to_lowercase() || line[..at].ends_with("text: ") || line[..at].ends_with("label: ")
    }

    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { files(&path, out) } else { out.push(path) }
        }
    }

    #[test]
    fn dashboards_do_not_write_out_shared_texts() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut found, mut seen) = (Vec::new(), 0);
        for ui in DashboardUi::all() {
            for dir in [root.join("ui").join(ui.as_str()), root.join("src").join(ui.as_str())] {
                let mut all = Vec::new();
                files(&dir, &mut all);
                for path in all {
                    if path.ends_with("tests.rs") {
                        continue;
                    }
                    seen += 1;
                    let source = std::fs::read_to_string(&path).unwrap();
                    // Tests come last, and check the words themselves.
                    let end = source.lines().position(|l| l.ends_with("mod tests {")).unwrap_or(usize::MAX);
                    let code = source.lines().enumerate().take(end);
                    for (n, line) in code.filter(|(_, l)| !l.trim_start().starts_with("//")) {
                        // The remote's Play key has the same name as the button.
                        let key = line.contains("MediaPlay");
                        for (at, text) in texts(line) {
                            if !key && is_shared(line, at, text) {
                                found.push(format!("{}:{}: {text}", path.display(), n + 1));
                            }
                        }
                    }
                }
            }
        }
        assert!(seen > 100, "the source wasn't found");
        assert!(found.is_empty(), "use Words instead:\n{}", found.join("\n"));
    }
}
