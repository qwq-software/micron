use super::*;
mod matching;
mod options;
mod review;
mod usage;
use micron_document::checks::{self, Issue, Rule};

fn severity(rule: Rule) -> usize {
    match rule {
        Rule::BrokenInstance | Rule::BrokenTarget | Rule::MissingFont => 1,
        Rule::Contrast | Rule::SmallText | Rule::Target | Rule::Overflow | Rule::Depth => 2,
        _ => 3,
    }
}

fn title(rule: Rule) -> &'static str {
    match rule {
        Rule::MissingFont => "Missing font",
        Rule::Overflow => "Text overflow",
        Rule::BrokenInstance => "Missing main component",
        Rule::BrokenTarget => "Broken prototype link",
        Rule::SmallText => "Small text",
        Rule::Contrast => "Low contrast",
        Rule::Target => "Small targets",
        Rule::EmptyFrame => "Empty frames",
        Rule::Depth => "Deep nesting",
        Rule::Gap => "Off-scale gaps",
        Rule::Padding => "Off-scale padding",
        Rule::Radius => "Corner radius suggestions",
        Rule::DefaultName => "Default layer names",
        Rule::EmptyText => "Empty text layers",
        Rule::Pixel => "Subpixel geometry",
        Rule::Stack => "Auto layout candidates",
        Rule::UnboundFill => "Unbound fills",
        Rule::UnboundType => "Unbound typography",
        Rule::UnboundLayout => "Unbound dimensions",
    }
}
fn detail(issue: Issue) -> String {
    let Issue {
        rule,
        actual,
        minimum,
        ..
    } = issue;
    match rule {
        Rule::SmallText | Rule::Target => format!("{actual} px < {minimum} px"),
        Rule::Contrast => format!("{:.2}:1 < {minimum}:1", (actual * 100.).floor() / 100.),
        Rule::Pixel => format!(
            "{}  {} → {minimum} px",
            ["X", "Y", "W", "H"][issue.part.unwrap_or_default()],
            format!("{actual:.3}")
                .trim_end_matches('0')
                .trim_end_matches('.')
        ),
        Rule::Stack => format!(
            "{} · {actual}",
            tr(if issue.part == Some(0) {
                "Horizontal"
            } else {
                "Vertical"
            })
        ),
        Rule::UnboundFill => format!("#{:06X}", actual as u32),
        Rule::UnboundLayout | Rule::UnboundType => {
            use checks::matching::Field;
            let key = match issue.part.map(|i| Field::ALL[i]) {
                Some(Field::Radius) => "Corner radius",
                Some(Field::Stroke) => "Stroke weight",
                Some(Field::FontSize) => "Font size",
                Some(Field::LineHeight) => "Line height",
                _ => "Gap",
            };
            format!("{}  {actual} px", tr(key))
        }
        Rule::Overflow => format!("{actual} px > {minimum} px"),
        Rule::MissingFont | Rule::BrokenInstance | Rule::BrokenTarget => tr(title(rule)).to_owned(),
        Rule::Depth => format!("{actual} > {minimum}"),
        Rule::DefaultName => tr("Rename").to_owned(),
        Rule::EmptyText => tr("Empty text layers").to_owned(),
        Rule::Gap | Rule::Padding | Rule::Radius => {
            let key = match (rule, issue.part) {
                (Rule::Gap, Some(_)) => "Cross gap",
                (Rule::Gap, None) => "Gap",
                (Rule::Padding, Some(i)) => ["Top", "Right", "Bottom", "Left"][i],
                (Rule::Radius, Some(i)) => {
                    ["Top left", "Top right", "Bottom right", "Bottom left"][i]
                }
                (Rule::Padding, None) => "Padding",
                _ => "Corner radius",
            };
            format!("{}  {actual} → {minimum} px", tr(key))
        }
        Rule::EmptyFrame => tr("No child layers").to_owned(),
    }
}

// Group once per scan. Scope changes reuse measured values and the page
// report stays shared while viewing the unfiltered results.
#[derive(Default, PartialEq)]
struct Report {
    groups: [Vec<Issue>; Rule::ALL.len()],
    count: usize,
}
impl Report {
    fn checklist(&self, page: &str, layers: &[Layer]) -> String {
        use std::fmt::Write;
        // Keep pasted layer names on one line and prevent embedded Markdown
        // from becoming links or headings in a handoff issue.
        fn literal(s: &str) -> String {
            let mut out = String::new();
            for c in s.chars() {
                if c.is_control() {
                    out.push(' ');
                    continue;
                }
                if matches!(
                    c,
                    '\\' | '[' | ']' | '<' | '>' | '*' | '_' | '`' | '|' | '~' | '!'
                ) {
                    out.push('\\');
                }
                out.push(c);
            }
            out
        }
        let mut out = format!(
            "## {} · {} ({})\n",
            tr("Design checks"),
            literal(page),
            self.count
        );
        let mut path = Vec::new();
        for rule in Rule::ALL {
            let items = &self.groups[rule as usize];
            if items.is_empty() {
                continue;
            }
            let _ = writeln!(out, "\n### {} ({})\n", tr(title(rule)), items.len());
            for &issue in items {
                path.clear();
                let mut next = Some(issue.id);
                while let Some(l) = next.and_then(|id| layers.get(id)) {
                    path.push(l.name.as_str());
                    next = l.parent;
                    if path.len() == 8 {
                        break;
                    }
                }
                out.push_str("- [ ] ");
                if next.is_some() {
                    out.push_str("… / ");
                }
                for (i, name) in path.iter().rev().enumerate() {
                    if i > 0 {
                        out.push_str(" / ");
                    }
                    out.push_str(&literal(name));
                }
                let _ = writeln!(out, " · {}", detail(issue));
            }
        }
        out
    }

    fn new(items: impl IntoIterator<Item = Issue>) -> Self {
        let mut report = Self::default();
        for item in items {
            report.groups[item.rule as usize].push(item);
            report.count += 1;
        }
        report
    }
    fn iter(&self) -> impl Iterator<Item = &Issue> {
        self.groups.iter().flatten()
    }
}
#[derive(Clone, Copy)]
struct Disclosure {
    category: Signal<usize>,
    show_usage: Signal<bool>,
    scope: Signal<usize>,
    level: Signal<usize>,
    filters: Signal<bool>,
    actions: Signal<bool>,
    expanded: Signal<Option<Rule>>,
}

fn toggle(
    id: &'static str,
    hint: &'static str,
    glyph: &str,
    shown: Signal<bool>,
    active: impl Fn() -> bool + 'static,
) -> View {
    button()
        .test_id(id)
        .tooltip(tip(hint))
        .w(px(theme::CONTROL))
        .h(px(theme::CONTROL))
        .rounded(px(5.))
        .bg(move || {
            rgb(tone(if active() {
                SELECT
            } else if shown.get() {
                GRAY
            } else {
                PAPER
            }))
        })
        .hover(|s| s.bg(rgb(tone(theme::FIELD_HOVER))))
        .on_press(move || shown.update(|v| *v = !*v))
        .child(icon(glyph, 16., INK))
}

fn action(id: &'static str, name: &'static str, click: impl Fn() + 'static) -> View {
    button()
        .flex_row()
        .mx(px(8.))
        .px(px(8.))
        .h(px(28.))
        .rounded(px(5.))
        .test_id(id)
        .hover(|s| s.bg(rgb(tone(GRAY))))
        .on_press(click)
        .child(label(name))
        .child(spacer())
        .child(icon(glyph!("chevron-right"), 12., MUTED))
}

fn group(
    expanded: Signal<Option<Rule>>,
    ed: Editor,
    scope: Signal<usize>,
    rule: Rule,
    issues: ui::element::Memo<std::rc::Rc<Report>>,
) -> View {
    // Reuse the scan when navigating; mount only one page of rows per rule.
    const PER_PAGE: usize = 5;
    let page = signal(0usize);

    view().child(dynamic(move || {
        let count = issues.with(|v| v.groups[rule as usize].len());
        if count == 0 {
            return view();
        }
        let last = (count - 1) / PER_PAGE;
        let current = page.get().min(last);
        let open = expanded.get() == Some(rule);
        let (header, caret) = trailing_fold(open);
        let mut section = view().child(divider()).child(
            header
                .pl(px(16.))
                .pr(px(8.))
                .test_id(title(rule))
                .on_press(move || expanded.set((!open).then_some(rule)))
                .child(
                    bold(title(rule))
                        .text_size(px(12.))
                        .number_of_lines(1)
                        .flex_shrink(1.),
                )
                .child(spacer())
                .child(
                    row()
                        .flex_shrink_0()
                        .ml(px(6.))
                        .px(px(6.))
                        .h(px(18.))
                        .gap(px(5.))
                        .rounded(px(9.))
                        .bg(rgb(tone(GRAY)))
                        .child(
                            view()
                                .w(px(5.))
                                .h(px(5.))
                                .rounded(px(3.))
                                .bg(rgb(check_color(severity(rule) as u8))),
                        )
                        .child(
                            text(count.to_string())
                                .text_size(px(10.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(tone(MUTED))),
                        ),
                )
                .child(caret.ml(px(6.)).test_id(&format!("check-caret-{rule:?}"))),
        );
        if !open {
            return section;
        }
        let items = issues.with(|v| {
            v.groups[rule as usize]
                .iter()
                .skip(current * PER_PAGE)
                .take(PER_PAGE)
                .copied()
                .collect::<Vec<_>>()
        });
        for issue in items {
            let id = issue.id;
            // A layer may have several findings. Only highlight the hovered row.
            let hovered = signal(false);
            section = section.child(
                feedback(center())
                    .flex_row()
                    .mx(px(8.))
                    .px(px(8.))
                    .gap(px(8.))
                    .h(px(44.))
                    .rounded(px(theme::RADIUS))
                    .test_id(&format!("check-{rule:?}-{id}-{:?}", issue.part))
                    .on_mouse_enter(move |_: &MouseEvent| {
                        hovered.set(true);
                        ed.ui.hover.set(Some(id))
                    })
                    .on_mouse_leave(move |_: &MouseEvent| {
                        hovered.set(false);
                        if ed.ui.hover.get() == Some(id) {
                            ed.ui.hover.set(None)
                        }
                    })
                    .bg(move || {
                        rgb(tone(if ed.selected.get() == Some(id) {
                            SELECT
                        } else if hovered.get() {
                            theme::HOVER
                        } else {
                            PAPER
                        }))
                    })
                    .active(|s| s.bg(rgb(tone(theme::FIELD_HOVER))))
                    .on_press(move || {
                        if let Some(page) = ed.layers.with(|ls| ls.get(id).map(|l| l.page)) {
                            if page != ed.page.get() {
                                ed.switch(page);
                            }
                            ed.ui.inspect.focus.set(None);
                            ed.reveal_layer(id);
                            if scope.get() == 1 {
                                ed.center_layer(id);
                            } else {
                                ed.focus(id);
                            }
                        }
                    })
                    .child(
                        view()
                            .flex_1()
                            .gap(px(3.))
                            .child(
                                text(move || {
                                    ed.layers.with(|ls| {
                                        ls.get(id)
                                            .map(|l| {
                                                if scope.get() == 2 {
                                                    ed.pages.with(|pages| {
                                                        format!(
                                                            "{} / {}",
                                                            pages
                                                                .get(l.page)
                                                                .map_or("", String::as_str),
                                                            l.name
                                                        )
                                                    })
                                                } else {
                                                    l.name.clone()
                                                }
                                            })
                                            .unwrap_or_default()
                                    })
                                })
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                            )
                            .child(
                                text(detail(issue))
                                    .number_of_lines(1)
                                    .text_size(px(10.))
                                    .text_color(rgb(tone(MUTED))),
                            ),
                    )
                    .child(center().w(px(12.)).flex_shrink_0().child(dynamic(move || {
                        if hovered.get() || ed.selected.get() == Some(id) {
                            center().child(icon(
                                glyph!("chevron-right"),
                                11.,
                                if ed.selected.get() == Some(id) {
                                    BLUE
                                } else {
                                    MUTED
                                },
                            ))
                        } else {
                            view()
                        }
                    }))),
            );
        }
        if last > 0 {
            section = section.child(
                row()
                    .px(px(12.))
                    .h(px(32.))
                    .child(spacer())
                    .child(result_pager(page, last + 1)),
            );
        }
        section.pb(px(8.))
    }))
}

fn diagnostics(
    ls: &[Layer],
    id: usize,
    l: &Layer,
    measure: bool,
    fonts_enabled: bool,
    report: &mut dyn FnMut(Rule, f64, f64),
) {
    if l.instance
        && l.library_link.is_none()
        && l.source
            .and_then(|j| ls.get(j))
            .is_none_or(|master| !master.component || master.instance)
    {
        report(Rule::BrokenInstance, 0., 0.);
    }
    if l.target
        .is_some_and(|j| j == id || ls.get(j).is_none_or(|t| t.page != l.page || !t.visible))
    {
        report(Rule::BrokenTarget, 0., 0.);
    }
    if l.kind != 4 || l.content.trim().is_empty() {
        return;
    }
    if fonts_enabled
        && std::iter::once(l.font_name())
            .chain(l.style.runs.iter().map(document::Run::font_name))
            .any(|name| !fonts::installed(name))
    {
        report(Rule::MissingFont, 0., 0.);
    }
    if measure && l.style.sizing[1] != layout::Size::Hug && l.style.max_lines == 0 {
        let height = l.content_height();
        if height > l.h {
            report(Rule::Overflow, height as f64, l.h as f64)
        }
    }
}

pub(super) fn panel(ed: Editor) -> View {
    view().test_id("Page checks").child(dynamic(move || {
        let scope = signal(0usize);
        let level = signal(0usize);
        let scoped = computed(move || scope.get() == 1);
        let options = options::Options::new();
        let variables = computed(move || options.variables_enabled());
        let text_checks = computed(move || {
            options
                .enabled
                .with(|e| (e[Rule::Overflow as usize], e[Rule::MissingFont as usize]))
        });
        let file_scope = computed(move || scope.get() == 2);
        let all = computed(move || {
            let (measure, fonts_enabled) = text_checks.get();
            let whole = file_scope.get();
            ed.page_index.with(|index| {
                ed.layers.with(|ls| {
                    ed.backgrounds.with(|bgs| {
                        let mut found = Vec::new();
                        let pages = if whole {
                            0..bgs.len()
                        } else {
                            ed.page.get()..ed.page.get() + 1
                        };
                        for page in pages {
                            let (Some(order), Some(bg)) = (index.pages.get(&page), bgs.get(page))
                            else {
                                continue;
                            };
                            if order.is_empty() {
                                continue;
                            }
                            found.extend(checks::scan_with_diagnostics(
                                ls,
                                order,
                                bg,
                                options.profile.get(),
                                variables.get(),
                                |id, l, report| {
                                    diagnostics(ls, id, l, measure, fonts_enabled, report)
                                },
                            ));
                        }
                        std::rc::Rc::new(Report::new(found))
                    })
                })
            })
        });
        let category = signal(0usize);
        let disclosure = Disclosure {
            category,
            show_usage: signal(false),
            scope,
            level,
            filters: signal(false),
            actions: signal(false),
            expanded: signal(None),
        };
        let draft: review::Draft = signal(None);
        let show_usage = disclosure.show_usage;
        let matches: matching::Draft = signal(None);
        // Retain the page backdrop for contrast when inspecting a subtree.
        let issues = computed(move || {
            let filter = category.get();
            let rank = level.get();
            let enabled = options.enabled.get();
            let query = options.query.with(|s| s.trim().to_lowercase());
            if scope.get() != 1
                && rank == 0
                && filter == 0
                && query.is_empty()
                && (enabled == options::defaults() || enabled.iter().all(|b| *b))
            {
                return all.get();
            }
            let mask = if scope.get() == 1 {
                let ids = ed.ids();
                if ids.is_empty() {
                    return std::rc::Rc::new(Report::default());
                }
                Some(ed.branch_mask(ids))
            } else {
                None
            };
            let names = (!query.is_empty()).then(|| {
                ed.layers.with(|ls| {
                    let mut matches = vec![None; ls.len()];
                    all.with(|v| {
                        for issue in v.iter() {
                            matches[issue.id].get_or_insert_with(|| {
                                ls[issue.id].name.to_lowercase().contains(&query)
                            });
                        }
                    });
                    matches
                })
            });
            all.with(|v| {
                std::rc::Rc::new(Report::new(v.iter().copied().filter(|issue| {
                    let group = match issue.rule {
                        Rule::Contrast | Rule::Target | Rule::SmallText => 1,
                        Rule::Gap
                        | Rule::Padding
                        | Rule::Radius
                        | Rule::Stack
                        | Rule::Pixel
                        | Rule::Overflow => 2,
                        Rule::UnboundFill | Rule::UnboundLayout | Rule::UnboundType => 4,
                        _ => 3,
                    };
                    enabled[issue.rule as usize]
                        && (rank == 0 || severity(issue.rule) == rank)
                        && names.as_ref().is_none_or(|m| m[issue.id] == Some(true))
                        && (filter == 0 || filter == group)
                        && mask
                            .as_ref()
                            .is_none_or(|m| m.get(issue.id) == Some(&Some(true)))
                })))
            })
        });
        ui::element::effect(move || {
            issues.with(|report| {
                let mut marks = vec![0u8; ed.layers.with_untracked(|ls| ls.len())];
                for issue in report.iter() {
                    let rank = severity(issue.rule) as u8;
                    if let Some(slot) = marks.get_mut(issue.id)
                        && (*slot == 0 || rank < *slot)
                    {
                        *slot = rank;
                    }
                }
                if ed.ui.inspect.markers.with_untracked(|v| v != &marks) {
                    ed.ui.inspect.markers.set(marks);
                }
                ed.ui.inspect.check_count.set(report.count);
            })
        });
        view().child(dynamic(move || {
            if matches.with(Option::is_some) {
                return matching::panel(ed, scoped, matches);
            }
            if draft.with(Option::is_some) {
                return review::panel(ed, draft);
            }
            if show_usage.get() {
                return usage::panel(ed, scoped, show_usage);
            }
            if options.open.get() {
                return options.settings();
            }
            results(ed, scoped, issues, draft, matches, options, disclosure)
        }))
    }))
}

fn results(
    ed: Editor,
    scoped: ui::element::Memo<bool>,
    issues: ui::element::Memo<std::rc::Rc<Report>>,
    draft: review::Draft,
    matches: matching::Draft,
    options: options::Options,
    disclosure: Disclosure,
) -> View {
    let Disclosure {
        category,
        show_usage,
        ..
    } = disclosure;
    view()
        .child(
            row()
                .pl(px(16.))
                .pr(px(10.))
                .h(px(38.))
                .gap(px(3.))
                .child(bold("Design checks"))
                .child(
                    text(move || issues.with(|v| v.count.to_string()))
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                )
                .child(spacer())
                .child(toggle(
                    "Checks filters",
                    "Search filters",
                    glyph!("search"),
                    disclosure.filters,
                    move || {
                        category.get() != 0
                            || disclosure.level.get() != 0
                            || options.query.with(|q| !q.trim().is_empty())
                            || options.customized()
                    },
                ))
                .child(when(
                    move || issues.with(|v| v.count != 0),
                    move || {
                        button()
                            .h(px(24.))
                            .w(px(24.))
                            .rounded(px(5.))
                            .hover(|s| s.bg(rgb(tone(GRAY))))
                            .test_id("Copy report")
                            .tooltip(tip("Copy report"))
                            .on_press(move || {
                                let report = issues.with(|v| {
                                    ed.pages.with(|pages| {
                                        ed.layers.with(|ls| {
                                            if disclosure.scope.get() == 2 {
                                                let mut pages_issues = std::collections::BTreeMap::<
                                                    usize,
                                                    Vec<Issue>,
                                                >::new(
                                                );
                                                for issue in v.iter() {
                                                    pages_issues
                                                        .entry(ls[issue.id].page)
                                                        .or_default()
                                                        .push(*issue);
                                                }
                                                return pages_issues
                                                    .into_iter()
                                                    .map(|(i, items)| {
                                                        Report::new(items).checklist(&pages[i], ls)
                                                    })
                                                    .collect::<Vec<_>>()
                                                    .join("\n");
                                            }
                                            v.checklist(
                                                pages.get(ed.page.get()).map_or("", String::as_str),
                                                ls,
                                            )
                                        })
                                    })
                                });
                                menu::copy_text(ed, report, "Copied");
                            })
                            .child(icon(glyph!("copy"), 14., INK))
                    },
                ))
                .child(toggle(
                    "Checks actions",
                    "More",
                    glyph!("dots"),
                    disclosure.actions,
                    || false,
                )),
        )
        .child(
            inspector_choices(
                disclosure.scope,
                ["Current page", "Selection", "Entire file"],
                "Checks ",
            )
            .mx(px(16.))
            .mb(px(8.)),
        )
        .child(when(
            move || disclosure.filters.get(),
            move || {
                view().child(options.filters(category)).child(
                    inspector_choices(
                        disclosure.level,
                        ["All", "Errors", "Warnings", "Suggestions"],
                        "Severity ",
                    )
                    .mx(px(12.))
                    .mb(px(8.)),
                )
            },
        ))
        .child(when(
            move || category.get() == 4 && !options.variables_enabled(),
            move || {
                outline()
                    .mx(px(16.))
                    .mb(px(8.))
                    .h(px(28.))
                    .justify_center()
                    .test_id("Check variable bindings")
                    .on_press(move || {
                        options.enabled.update(|e| {
                            for r in options::VARIABLE_RULES {
                                e[r as usize] = true;
                            }
                        })
                    })
                    .child(label("Check variable bindings"))
            },
        ))
        .child(when(
            move || disclosure.actions.get(),
            move || {
                view()
                    .pb(px(6.))
                    .child(when(
                        move || disclosure.scope.get() != 2,
                        move || action("Style usage", "Style usage", move || show_usage.set(true)),
                    ))
                    .child(when(
                        move || {
                            disclosure.scope.get() != 2
                                && review::writable(ed)
                                && ed.vars.with(|vars| !vars.is_empty())
                                && ((category.get() == 0
                                    && options.query.with(|q| q.trim().is_empty())
                                    && !options.variables_enabled())
                                    || (matches!(category.get(), 0 | 4)
                                        && issues.with(|v| {
                                            options::VARIABLE_RULES
                                                .iter()
                                                .any(|r| !v.groups[*r as usize].is_empty())
                                        })))
                        },
                        move || {
                            action("Match variables", "Match variables", move || {
                                matching::start_filtered(
                                    ed,
                                    scoped.get(),
                                    matches,
                                    None,
                                    options.variables_enabled().then(|| issues.get()),
                                )
                            })
                        },
                    ))
                    .child(when(
                        move || {
                            review::writable(ed)
                                && issues.with(|r| {
                                    [
                                        Rule::SmallText,
                                        Rule::Gap,
                                        Rule::Radius,
                                        Rule::Padding,
                                        Rule::Pixel,
                                        Rule::Contrast,
                                    ]
                                    .iter()
                                    .any(|&rule| !r.groups[rule as usize].is_empty())
                                })
                        },
                        move || {
                            action("Review layout fixes", "Review changes", move || {
                                review::start(ed, &issues.get(), draft)
                            })
                        },
                    ))
            },
        ))
        .child(when(
            move || {
                issues.with(|v| v.count == 0)
                    && (category.get() != 4 || options.variables_enabled())
            },
            move || {
                row()
                    .px(px(16.))
                    .gap(px(6.))
                    .h(px(36.))
                    .child(dynamic(move || {
                        label(if scoped.get() && ed.selected.get().is_none() {
                            "Select a layer first"
                        } else if !options.query.with(|q| q.trim().is_empty())
                            || options.enabled.get() != options::defaults()
                            || category.get() != 0
                            || disclosure.level.get() != 0
                        {
                            "No matching issues"
                        } else {
                            "No issues found"
                        })
                    }))
            },
        ))
        .children(
            Rule::ALL
                .into_iter()
                .map(move |rule| group(disclosure.expanded, ed, disclosure.scope, rule, issues)),
        )
}

#[test]
fn checklist_keeps_the_parent_path_and_escapes_untrusted_names() {
    let mut child = Layer::new("Badge\n[link](url)", 0);
    child.parent = Some(0);
    let layers = [Layer::new("Card", 0), child];
    let report = Report::new([Issue {
        id: 1,
        rule: Rule::SmallText,
        actual: 10.,
        minimum: 12.,
        part: None,
    }]);
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, output) = ui::element::create_root(move || report.checklist("Page", &layers));
    owner.dispose();
    assert!(output.contains(r"- [ ] Card / Badge \[link\](url)"));
    assert_eq!(output.matches("- [ ]").count(), 1);
}

#[test]
fn optional_text_checks_and_invalid_references() {
    let mut l = Layer::new("Label", 0);
    l.kind = 4;
    l.content = "One\nTwo".into();
    l.style.sizing = [layout::Size::Hug, layout::Size::Fixed];
    l.h = 1;
    l.set_font_name("Micron missing test family 124782");
    l.target = Some(0);
    let scan = |l: &Layer, extended: bool| {
        let mut rules = Vec::new();
        diagnostics(
            std::slice::from_ref(l),
            0,
            l,
            extended,
            extended,
            &mut |rule, _, _| rules.push(rule),
        );
        rules
    };
    assert_eq!(scan(&l, false), [Rule::BrokenTarget]);
    assert_eq!(
        scan(&l, true),
        [Rule::BrokenTarget, Rule::MissingFont, Rule::Overflow]
    );
    l.style.max_lines = 1;
    l.target = None;
    l.instance = true;
    assert_eq!(scan(&l, true), [Rule::BrokenInstance, Rule::MissingFont]);
}
