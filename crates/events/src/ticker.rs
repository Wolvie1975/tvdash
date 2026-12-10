//! Read-only queries for the news and sports ticker: live and just-finished games from
//! `dbo.SportsScoreboard`, and recent MyNewsFeed headlines (`dbo.Pages`) sorted into sections.
//!
//! The database stores UTC. "Yesterday" for `ScoreboardDate` is the Central Time date.

use std::collections::HashSet;
use std::time::Duration as StdDuration;

use chrono::{Days, Duration, NaiveDate, NaiveDateTime, Utc};
use tiberius::numeric::Numeric;
use tvdash_core::config::EventsConfig;

use crate::{EventsError, connect, format::today_central, scoreboard::format_numeric};

/// The whole fetch (connect, login and queries) must finish within this.
pub const FETCH_TIMEOUT: StdDuration = StdDuration::from_secs(15);

/// A live-like row not observed for this long is stuck, not live (same rule as the Scoreboard).
const STALE_AFTER_MIN: i64 = 25;

/// Headlines kept per section.
pub const PER_SECTION: usize = 5;

/// MyNewsFeed's limit on comma-separated topic terms.
const MAX_TERMS: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreRow {
    pub event_id: String,
    pub league: String,
    pub sport: String,
    /// Lower-cased: "live" | "delayed" | "suspended" | "final".
    pub status: String,
    pub status_text: Option<String>,
    pub period: Option<i32>,
    pub display_clock: Option<String>,
    pub away_name: String,
    pub home_name: String,
    pub away_score: Option<String>,
    pub home_score: Option<String>,
    /// ESPN team logo (`AwayLogoUrl`, `HomeLogoUrl`); the ticker draws these instead of names.
    pub away_logo_url: Option<String>,
    pub home_logo_url: Option<String>,
    pub starts_at_utc: Option<NaiveDateTime>,
    pub scoreboard_date: NaiveDate,
    pub last_observed_at_utc: NaiveDateTime,
    pub is_stale: bool,
}

impl ScoreRow {
    /// Unique across leagues.
    pub fn key(&self) -> String {
        format!("{}|{}", self.league, self.event_id)
    }

    pub fn is_live_like(&self) -> bool {
        matches!(self.status.as_str(), "live" | "delayed" | "suspended")
    }

    pub fn is_final(&self) -> bool {
        self.status == "final"
    }

    /// A live-like row that's marked stale or hasn't been observed for 25 min.
    pub fn is_stuck(&self, now_utc: NaiveDateTime) -> bool {
        self.is_live_like()
            && (self.is_stale
                || now_utc.signed_duration_since(self.last_observed_at_utc) > Duration::minutes(STALE_AFTER_MIN))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadlineRow {
    pub title: String,
    pub description: String,
    pub url: String,
    /// `COALESCE(Published, ScrapedAt)`, UTC.
    pub at_utc: NaiveDateTime,
    /// `Sources.Label`.
    pub source_label: String,
    pub source_url: String,
    /// `SourceCategories.Category_Name`, empty when the source has no category.
    pub category: String,
    /// `SourceCategories.NewsHub`, lower-cased; "headlines" when the source has no category.
    pub hub: String,
}

/// One "Your topics" row from a MyDailyFeed profile.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TopicRow {
    pub terms: Vec<String>,
    pub except: Vec<String>,
    /// None = every hub.
    pub hub: Option<String>,
}

impl TopicRow {
    pub fn new(terms: &str, except: &str, hub: Option<&str>) -> Self {
        Self {
            terms: split_terms(terms),
            except: split_terms(except),
            hub: hub.map(|h| h.trim().to_ascii_lowercase()).filter(|h| !h.is_empty()),
        }
    }

    /// Any term is a whole word in the title or description, no except-term is, and the hub fits.
    pub fn matches(&self, row: &HeadlineRow) -> bool {
        if self.hub.as_deref().is_some_and(|h| h != row.hub) {
            return false;
        }
        let hay = format!("{}\n{}", row.title, row.description).to_lowercase();
        self.terms.iter().any(|t| has_whole_word(&hay, t)) && !self.except.iter().any(|t| has_whole_word(&hay, t))
    }
}

fn split_terms(s: &str) -> Vec<String> {
    s.split(',')
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty())
        .take(MAX_TERMS)
        .collect()
}

/// `needle` (already lower-cased) appears in `hay` (lower-cased) with no letter or digit
/// right before or after it.
pub fn has_whole_word(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(pos) = hay[from..].find(needle) {
        let start = from + pos;
        let end = start + needle.len();
        let before_ok = hay[..start].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after_ok = hay[end..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
        from = start + hay[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// Headlines per section, in `TickerConfig::SECTIONS` order. Only non-empty sections.
pub type Sections = Vec<(&'static str, Vec<HeadlineRow>)>;

/// The section a row belongs to by its source, before Your topics takes any.
fn home_section(row: &HeadlineRow) -> Option<&'static str> {
    if row.category.trim().eq_ignore_ascii_case("Kansas City News") {
        return Some("kansas-city");
    }
    match row.hub.as_str() {
        "headlines" => Some("news"),
        "sports" => Some("sports"),
        "entertainment" => Some("entertainment"),
        "tech" => Some("tech"),
        _ => None,
    }
}

/// Sort `rows` (newest first) into the chosen sections. Duplicate titles are dropped (the newest
/// stays). A row matching one of `topics` goes to "topics" only, when "topics" is chosen and
/// there are topics. Each section keeps at most `PER_SECTION` rows.
pub fn sort_sections(rows: Vec<HeadlineRow>, chosen: &[String], topics: &[TopicRow]) -> Sections {
    sort_sections_capped(rows, chosen, topics, PER_SECTION)
}

/// [`sort_sections`] keeping up to `cap` rows per section.
pub fn sort_sections_capped(rows: Vec<HeadlineRow>, chosen: &[String], topics: &[TopicRow], cap: usize) -> Sections {
    let use_topics = !topics.is_empty() && chosen.iter().any(|s| s == "topics");
    let mut seen = HashSet::new();
    let mut out: Sections = tvdash_core::config::TickerConfig::SECTIONS
        .iter()
        .filter(|s| chosen.iter().any(|c| c.as_str() == **s))
        .map(|&s| (s, Vec::new()))
        .collect();
    for row in rows {
        if !seen.insert(row.title.trim().to_lowercase()) {
            continue;
        }
        let section = if use_topics && topics.iter().any(|t| t.matches(&row)) {
            Some("topics")
        } else {
            home_section(&row)
        };
        if let Some(list) = section.and_then(|s| out.iter_mut().find(|(n, _)| *n == s)).map(|(_, l)| l)
            && list.len() < cap
        {
            list.push(row);
        }
    }
    out.retain(|(_, l)| !l.is_empty());
    out
}

async fn with_timeout<T>(fut: impl Future<Output = Result<T, EventsError>>) -> Result<T, EventsError> {
    tokio::time::timeout(FETCH_TIMEOUT, fut)
        .await
        .map_err(|_| EventsError::Connect(format!("timed out after {} s", FETCH_TIMEOUT.as_secs())))?
}

/// Live-like and final games from yesterday (CT) on, stuck rows dropped, ordered by league
/// and start time.
/// A logo URL worth fetching: trimmed, non-empty, http(s).
fn logo_url(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim).filter(|u| u.starts_with("https://") || u.starts_with("http://")).map(str::to_string)
}

pub async fn fetch_scores(cfg: &EventsConfig, password: &str) -> Result<Vec<ScoreRow>, EventsError> {
    if password.trim().is_empty() {
        return Err(EventsError::MissingPassword);
    }
    with_timeout(async {
        let mut client = connect(cfg, password).await?;
        let yesterday = today_central().checked_sub_days(Days::new(1)).unwrap_or_else(today_central);
        let rows = client
            .query(
                r#"
SELECT g.EventId, g.League, g.Sport, g.Status, g.StatusText, g.Period, g.DisplayClock,
       g.AwayName, g.HomeName, g.AwayScore, g.HomeScore,
       g.StartsAtUtc, g.ScoreboardDate, g.LastObservedAtUtc, g.IsStale,
       g.AwayLogoUrl, g.HomeLogoUrl
FROM dbo.SportsScoreboard g
WHERE g.Status IN ('live', 'delayed', 'suspended', 'final')
  AND g.ScoreboardDate >= @P1
  AND g.League <> 'womens-college-basketball'
ORDER BY g.League, g.StartsAtUtc
"#,
                &[&yesterday],
            )
            .await?
            .into_first_result()
            .await?;
        let now_utc = Utc::now().naive_utc();
        Ok(rows
            .into_iter()
            .map(|r| ScoreRow {
                event_id: r.get::<&str, _>(0).unwrap_or_default().to_string(),
                league: r.get::<&str, _>(1).unwrap_or_default().to_string(),
                sport: r.get::<&str, _>(2).unwrap_or_default().to_string(),
                status: r.get::<&str, _>(3).unwrap_or_default().trim().to_ascii_lowercase(),
                status_text: r.get::<&str, _>(4).map(str::to_string),
                period: r.get::<i32, _>(5),
                display_clock: r.get::<&str, _>(6).map(str::to_string),
                away_name: r.get::<&str, _>(7).unwrap_or_default().to_string(),
                home_name: r.get::<&str, _>(8).unwrap_or_default().to_string(),
                away_score: r.get::<Numeric, _>(9).map(format_numeric),
                home_score: r.get::<Numeric, _>(10).map(format_numeric),
                starts_at_utc: r.get::<NaiveDateTime, _>(11),
                scoreboard_date: r.get::<NaiveDate, _>(12).unwrap_or(yesterday),
                last_observed_at_utc: r.get::<NaiveDateTime, _>(13).unwrap_or_default(),
                is_stale: r.get::<bool, _>(14).unwrap_or(false),
                away_logo_url: logo_url(r.get::<&str, _>(15)),
                home_logo_url: logo_url(r.get::<&str, _>(16)),
            })
            .filter(|row| !row.is_stuck(now_utc))
            .collect())
    })
    .await
}

/// Headlines from the last `max_age_hours`, sorted into `sections`. Your topics come from the
/// MyDailyFeed profile named `topics_profile` (empty = none).
pub async fn fetch_headlines(
    cfg: &EventsConfig,
    password: &str,
    max_age_hours: u32,
    sections: &[String],
    topics_profile: &str,
) -> Result<Sections, EventsError> {
    if password.trim().is_empty() {
        return Err(EventsError::MissingPassword);
    }
    with_timeout(async {
        let mut client = connect(cfg, password).await?;
        let topics = read_topics(&mut client, topics_profile).await?;
        let rows = read_headlines(&mut client, max_age_hours).await?;
        Ok(sort_sections(rows, sections, &topics))
    })
    .await
}

/// What Settings › Sports & ticker shows: every section's headlines (not capped), the live
/// games, and the Your topics profile's topics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Preview {
    pub scores: Vec<ScoreRow>,
    pub sections: Sections,
    pub topics: Vec<TopicRow>,
}

/// One fetch for Settings (same queries and timeout as the ticker's own).
pub async fn fetch_preview(
    cfg: &EventsConfig,
    password: &str,
    max_age_hours: u32,
    topics_profile: &str,
) -> Result<Preview, EventsError> {
    let scores = fetch_scores(cfg, password).await?;
    with_timeout(async {
        let mut client = connect(cfg, password).await?;
        let topics = read_topics(&mut client, topics_profile).await?;
        let rows = read_headlines(&mut client, max_age_hours).await?;
        let all: Vec<String> = tvdash_core::config::TickerConfig::SECTIONS.iter().map(|s| s.to_string()).collect();
        Ok(Preview { scores, sections: sort_sections_capped(rows, &all, &topics, usize::MAX), topics })
    })
    .await
}

async fn read_headlines(
    client: &mut tiberius::Client<tokio_util::compat::Compat<tokio::net::TcpStream>>,
    max_age_hours: u32,
) -> Result<Vec<HeadlineRow>, EventsError> {
    let since = Utc::now().naive_utc() - Duration::hours(i64::from(max_age_hours));
    let rows = client
        .query(
            r#"
SELECT TOP (400) p.Title, p.Description, p.Url,
       COALESCE(p.Published, p.ScrapedAt) AS At,
       s.Label, s.Url AS SourceUrl,
       c.Category_Name AS CategoryName,
       COALESCE(c.NewsHub, 'headlines') AS Hub
FROM dbo.Pages p
JOIN dbo.Sources s ON s.Id = p.SourceId
LEFT JOIN dbo.SourceCategories c ON c.Id = s.SourceCategoryId
WHERE s.Enabled = 1
  AND COALESCE(p.Published, p.ScrapedAt) >= @P1
ORDER BY COALESCE(p.Published, p.ScrapedAt) DESC
"#,
            &[&since],
        )
        .await?
        .into_first_result()
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| HeadlineRow {
            title: r.get::<&str, _>(0).unwrap_or_default().to_string(),
            description: r.get::<&str, _>(1).unwrap_or_default().to_string(),
            url: r.get::<&str, _>(2).unwrap_or_default().to_string(),
            at_utc: r.get::<NaiveDateTime, _>(3).unwrap_or_default(),
            source_label: r.get::<&str, _>(4).unwrap_or_default().to_string(),
            source_url: r.get::<&str, _>(5).unwrap_or_default().to_string(),
            category: r.get::<&str, _>(6).unwrap_or_default().to_string(),
            hub: r.get::<&str, _>(7).unwrap_or("headlines").trim().to_ascii_lowercase(),
        })
        .filter(|h| !h.title.trim().is_empty())
        .collect())
}

async fn read_topics(
    client: &mut tiberius::Client<tokio_util::compat::Compat<tokio::net::TcpStream>>,
    profile: &str,
) -> Result<Vec<TopicRow>, EventsError> {
    let profile = profile.trim();
    if profile.is_empty() {
        return Ok(Vec::new());
    }
    let rows = client
        .query(
            r#"
SELECT t.Terms, t.ExceptTerms, t.Hub
FROM dbo.MyDailyFeedProfileTopics t
JOIN dbo.MyDailyFeedProfiles p ON p.Id = t.ProfileId
WHERE p.Name = @P1
"#,
            &[&profile],
        )
        .await?
        .into_first_result()
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            TopicRow::new(r.get::<&str, _>(0).unwrap_or_default(), r.get::<&str, _>(1).unwrap_or_default(), r.get::<&str, _>(2))
        })
        .filter(|t| !t.terms.is_empty())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(title: &str, hub: &str, category: &str) -> HeadlineRow {
        HeadlineRow {
            title: title.into(),
            description: String::new(),
            url: "https://example.com/a".into(),
            at_utc: NaiveDateTime::default(),
            source_label: "Example".into(),
            source_url: "https://example.com".into(),
            category: category.into(),
            hub: hub.into(),
        }
    }

    fn chosen(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    fn score(status: &str, observed_min_ago: i64, stale: bool, now: NaiveDateTime) -> ScoreRow {
        ScoreRow {
            event_id: "1".into(),
            league: "nba".into(),
            sport: "basketball".into(),
            status: status.into(),
            status_text: None,
            period: None,
            display_clock: None,
            away_name: "A".into(),
            home_name: "B".into(),
            away_score: None,
            home_score: None,
            away_logo_url: None,
            home_logo_url: None,
            starts_at_utc: None,
            scoreboard_date: now.date(),
            last_observed_at_utc: now - Duration::minutes(observed_min_ago),
            is_stale: stale,
        }
    }

    #[test]
    fn stuck_live_rows_are_dropped_finals_are_not() {
        let now = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap().and_hms_opt(3, 0, 0).unwrap();
        assert!(!score("live", 5, false, now).is_stuck(now));
        assert!(score("live", 26, false, now).is_stuck(now));
        assert!(score("delayed", 1, true, now).is_stuck(now));
        assert!(score("suspended", 30, false, now).is_stuck(now));
        assert!(!score("final", 300, true, now).is_stuck(now));
    }

    #[test]
    fn whole_word_matching() {
        assert!(has_whole_word("chiefs win again", "chiefs"));
        assert!(has_whole_word("go, chiefs!", "chiefs"));
        assert!(!has_whole_word("mischiefs abound", "chiefs"));
        assert!(!has_whole_word("chiefsfans", "chiefs"));
        assert!(has_whole_word("the kansas city chiefs", "kansas city"));
        assert!(has_whole_word("café owner", "café"));
        assert!(!has_whole_word("anything", ""));
    }

    #[test]
    fn topic_terms_except_terms_and_hub() {
        let t = TopicRow::new(" Chiefs , Mahomes,,", "fantasy", None);
        assert_eq!(t.terms, ["chiefs", "mahomes"]);
        assert!(t.matches(&head("Mahomes throws three TDs", "sports", "")));
        assert!(!t.matches(&head("Chiefs fantasy picks", "sports", "")));
        let mut row = head("Quiet day", "sports", "");
        row.description = "The CHIEFS rested starters".into();
        assert!(t.matches(&row));
        let hub_only = TopicRow::new("chiefs", "", Some("Headlines"));
        assert!(!hub_only.matches(&head("Chiefs win", "sports", "")));
        assert!(hub_only.matches(&head("Chiefs win", "headlines", "Kansas City News")));
        assert_eq!(TopicRow::new("a,b,c,d,e,f,g", "", None).terms.len(), 5);
    }

    #[test]
    fn rows_sort_into_sections_in_settings_order() {
        let rows = vec![
            head("Tech one", "tech", "Gadgets"),
            head("KC one", "headlines", "Kansas City News"),
            head("News one", "headlines", ""),
            head("Sports one", "sports", "NFL"),
            head("Movie one", "entertainment", ""),
            head("Other hub", "science", ""),
        ];
        let s = sort_sections(rows, &chosen(&["tech", "sports", "news", "kansas-city"]), &[]);
        let names: Vec<_> = s.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, ["news", "kansas-city", "sports", "tech"]);
        assert_eq!(s[1].1[0].title, "KC one");
    }

    #[test]
    fn topic_matches_move_out_of_their_section_once() {
        let rows = vec![head("Chiefs clinch", "sports", ""), head("Royals stadium vote", "headlines", "Kansas City News")];
        let topics = [TopicRow::new("chiefs", "", None)];
        let s = sort_sections(rows.clone(), &chosen(&["kansas-city", "topics", "sports"]), &topics);
        assert_eq!(s.iter().map(|(n, l)| (*n, l.len())).collect::<Vec<_>>(), [("kansas-city", 1), ("topics", 1)]);
        // Topics not chosen: the row stays in its own section.
        let s = sort_sections(rows, &chosen(&["sports"]), &topics);
        assert_eq!(s, vec![("sports", vec![head("Chiefs clinch", "sports", "")])]);
    }

    #[test]
    fn preview_sort_is_not_capped() {
        let rows: Vec<_> = (0..9).map(|i| head(&format!("Story {i}"), "headlines", "")).collect();
        let s = sort_sections_capped(rows, &chosen(&["news"]), &[], usize::MAX);
        assert_eq!(s[0].1.len(), 9);
    }

    #[test]
    fn duplicate_titles_dropped_and_sections_capped() {
        let mut rows = vec![head("Same Story ", "headlines", ""), head("same story", "sports", "")];
        for i in 0..9 {
            rows.push(head(&format!("Story {i}"), "headlines", ""));
        }
        let s = sort_sections(rows, &chosen(&["news", "sports"]), &[]);
        assert_eq!(s.len(), 1, "the sports copy was a duplicate");
        assert_eq!(s[0].1.len(), PER_SECTION);
        assert_eq!(s[0].1[0].title, "Same Story ");
    }

    #[test]
    fn logo_url_keeps_only_web_addresses() {
        assert_eq!(logo_url(Some(" https://a.espncdn.com/x.png ")).as_deref(), Some("https://a.espncdn.com/x.png"));
        assert_eq!(logo_url(Some("")), None);
        assert_eq!(logo_url(Some("file:///etc/passwd")), None);
        assert_eq!(logo_url(None), None);
    }
}
