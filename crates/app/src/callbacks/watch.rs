//! Where to watch, and the streaming sites.

use slint::ComponentHandle;
use tracing::warn;
use tvdash_core::Command;
use tvdash_core::config::StreamingSite;

use crate::{bridge, watch_ui, LaptopWindow, Library, Nav, SiteEditor, Watch};

pub(super) fn wire_watch(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let w = laptop.global::<Watch>();

    let (weak, s) = (laptop.as_weak(), send.clone());
    w.on_edited(move |q| {
        if let Some(l) = weak.upgrade() {
            let s = s.clone();
            watch_ui::debounce(&l, q.to_string(), move |q| s(Command::WhereToWatch(q)));
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    w.on_search(move |q| {
        if let Some(l) = weak.upgrade()
            && watch_ui::start(&l, &q)
        {
            s(Command::WhereToWatch(q.trim().to_owned()));
        }
    });

    let weak = laptop.as_weak();
    w.on_select(move |key| {
        if let Some(l) = weak.upgrade() {
            if l.global::<crate::TvUi>().get_layout_tv()
                && let Some(hit) = watch_ui::hit(&key)
                && let Some(item) = hit.library
                && item.kind == tvdash_core::models::MediaKind::Movie
                && item.source == tvdash_core::models::SourceKind::Plex
            {
                l.global::<Library>().invoke_open_movie(item.id.into());
                return;
            }
            watch_ui::select(&l, &key);
        }
    });

    let weak = laptop.as_weak();
    w.on_close_detail(move || {
        if let Some(l) = weak.upgrade() {
            l.global::<Watch>().set_detail_open(false);
            crate::tv_nav::sync(&l);
        }
    });

    let weak = laptop.as_weak();
    w.on_action(move |a| {
        let Some(l) = weak.upgrade() else { return };
        let Some(hit) = watch_ui::hit(&l.global::<Watch>().get_selected()) else { return };
        match a.kind.as_str() {
            "play" => {
                if let Some(item) = hit.library {
                    send(Command::Play(item));
                    l.global::<Watch>().set_detail_open(false);
                    if l.global::<crate::TvUi>().get_layout_tv() {
                        crate::tv_nav::go_home(&l);
                    }
                    l.global::<Nav>().set_page("home".into());
                }
            }
            "library" => {
                if l.global::<crate::TvUi>().get_layout_tv() {
                    l.global::<Watch>().set_detail_open(false);
                    if let Some(item) = hit.library.filter(|i| i.kind == tvdash_core::models::MediaKind::Series) {
                        l.global::<Library>().invoke_open_show(item.id.into());
                        return;
                    }
                    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Library);
                }
                let lib = l.global::<Library>();
                lib.set_query(hit.title.as_str().into());
                if bridge::start_search(&l, &hit.title) {
                    send(Command::Search(hit.title.clone()));
                }
                l.global::<Nav>().set_page("library".into());
            }
            "open" if a.site >= 0 => {
                send(Command::OpenOnService { site: a.site as usize, title: hit.title });
            }
            "tmdb" => {
                if let Some(url) = hit.link {
                    send(Command::OpenUrl { label: "TMDB".into(), url });
                }
            }
            other => warn!(kind = other, "unknown Where to watch action"),
        }
    });
}

/// Parse "8, 1796 15" into provider IDs.
pub fn parse_providers(text: &str) -> Result<Vec<u32>, String> {
    text.split([',', ' ', ';'])
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| t.parse::<u32>().map_err(|_| format!("“{t}” isn't a TMDB provider ID (a number).")))
        .collect()
}

pub(super) fn wire_site_editor(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let ed = laptop.global::<SiteEditor>();

    let weak = laptop.as_weak();
    ed.on_add(move || {
        let Some(l) = weak.upgrade() else { return };
        let ed = l.global::<SiteEditor>();
        ed.set_index(-1);
        for set in [SiteEditor::set_name, SiteEditor::set_url, SiteEditor::set_search, SiteEditor::set_providers] {
            set(&ed, "".into());
        }
        ed.set_url("https://".into());
        ed.set_error("".into());
        ed.set_note("".into());
        ed.set_confirm_remove(false);
        ed.set_open(true);
    });

    let weak = laptop.as_weak();
    ed.on_edit(move |index| {
        let Some(l) = weak.upgrade() else { return };
        let Some(site) = bridge::sites().get(index as usize).cloned() else { return };
        let ed = l.global::<SiteEditor>();
        ed.set_index(index);
        ed.set_name(site.name.into());
        ed.set_url(site.url.into());
        ed.set_search(site.search_url.unwrap_or_default().into());
        let ids: Vec<String> = site.tmdb_providers.iter().map(u32::to_string).collect();
        ed.set_providers(ids.join(", ").into());
        ed.set_error("".into());
        ed.set_note("".into());
        ed.set_confirm_remove(false);
        ed.set_clear_cookies(true);
        ed.set_open(true);
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    ed.on_save(move || {
        let Some(l) = weak.upgrade() else { return };
        let ed = l.global::<SiteEditor>();
        let index = (ed.get_index() >= 0).then_some(ed.get_index() as usize);
        let all = bridge::sites();
        let result = parse_providers(&ed.get_providers()).and_then(|tmdb_providers| {
            // Fields the editor doesn't show are kept from the existing site.
            let existing = index.and_then(|i| all.get(i));
            let site = StreamingSite {
                name: ed.get_name().trim().to_owned(),
                url: ed.get_url().trim().to_owned(),
                search_url: Some(ed.get_search().trim().to_owned()).filter(|u| !u.is_empty()),
                tmdb_providers,
                hidden: existing.is_some_and(|x| x.hidden),
                logo: existing.and_then(|x| x.logo.clone()),
                logo_box: existing.and_then(|x| x.logo_box.clone()),
                hold_sleep_timer: existing.is_some_and(|x| x.hold_sleep_timer),
            };
            let others: Vec<&StreamingSite> =
                all.iter().enumerate().filter(|(i, _)| Some(*i) != index).map(|(_, x)| x).collect();
            site.validate(&others).map(|()| site)
        });
        match result {
            Ok(site) => {
                s(Command::SaveSite { index, site });
                ed.set_open(false);
            }
            Err(e) => ed.set_error(e.into()),
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    ed.on_test(move || {
        let Some(l) = weak.upgrade() else { return };
        let ed = l.global::<SiteEditor>();
        let url = ed.get_url().trim().to_owned();
        if url.starts_with("https://") || url.starts_with("http://") {
            ed.set_error("".into());
            s(Command::OpenUrl { label: "Test".into(), url });
        } else {
            ed.set_error("Enter a start page (https://…) to test.".into());
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    ed.on_remove(move || {
        let Some(l) = weak.upgrade() else { return };
        let ed = l.global::<SiteEditor>();
        if ed.get_index() >= 0 {
            s(Command::RemoveSite { index: ed.get_index() as usize, clear_cookies: ed.get_clear_cookies() });
        }
        ed.set_confirm_remove(false);
        ed.set_open(false);
    });

    let s = send.clone();
    ed.on_move(move |from, to| {
        if from >= 0 && to >= 0 {
            s(Command::MoveSite { from: from as usize, to: to as usize });
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    ed.on_find(move || {
        let Some(l) = weak.upgrade() else { return };
        let ed = l.global::<SiteEditor>();
        let name = ed.get_name().trim().to_owned();
        if name.is_empty() {
            ed.set_note("Type the tile name first.".into());
        } else {
            ed.set_note("Looking it up on TMDB…".into());
            s(Command::FindProviders(name));
        }
    });

    ed.on_set_hidden(move |index, hidden| {
        if index >= 0 {
            send(Command::SetSiteHidden(index as usize, hidden));
        }
    });
}
