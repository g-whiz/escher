use std::rc::Rc;
use std::sync::Arc;

use escher_group::SearchBudget;
use escher_project::{FoundResult, Project, StoredArrangement, TileColouring};
use escher_render::{HyperbolicModel, View};

use super::Session;
use super::artwork::Artwork;
use super::history::History;
use super::ring::RingMemory;
use crate::page::Page;
use crate::project::{Contents, LoadedSlot};
use crate::setup::Setup;
use crate::slots::{Picture, Slot, Slots};
use crate::symmetry::{Symmetry, explained};
use crate::tiles::{Arrangement, FoundArrangement, Tiles};

#[derive(Clone, Debug)]
pub(crate) struct Document {
    artwork: Artwork,
    view: View,
    model: HyperbolicModel,
    page: Page,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    Saved,
    Recovered,
}

#[derive(Debug, Default)]
pub(super) enum Saved {
    #[default]
    Nothing,
    As(Box<Document>),
    Never,
}

impl Saved {
    fn document(&self) -> Option<&Document> {
        match self {
            Self::As(document) => Some(document),
            Self::Nothing | Self::Never => None,
        }
    }
}

impl Document {
    fn has_same_work_as(&self, other: &Self) -> bool {
        let Self {
            artwork,
            view: _,
            model,
            page,
        } = self;
        let Artwork {
            symmetry,
            tiles,
            slots,
            look,
        } = artwork;
        (model, page) == (&other.model, &other.page)
            && (symmetry, tiles) == (&other.artwork.symmetry, &other.artwork.tiles)
            && *look == other.artwork.look
            && slots.stored() == other.artwork.slots.stored()
    }

    pub(crate) fn to_project(&self) -> Result<Project, String> {
        let symmetry = self.artwork.symmetry.as_ref();
        let symmetry = symmetry.ok_or("the project has no symmetry")?;
        let slots = self.artwork.slots.stored();
        let slots = slots
            .iter()
            .map(|slot| {
                let picture = slot.picture.as_ref().map(|picture| {
                    escher_project::Picture::new(&*picture.name, Arc::clone(&picture.file))
                });
                Ok(escher_project::Slot::new(
                    slot.colour,
                    picture.transpose()?,
                    slot.placement,
                ))
            })
            .collect::<escher_project::Result<_>>()
            .map_err(|error| explained(&error))?;
        let tiles = stored_tiles(symmetry, &self.artwork.tiles)?;
        let shape = symmetry.shape.values().to_vec();
        escher_project::Symmetry::new(symmetry.signature.clone(), shape)
            .and_then(|stored| {
                Project::new(
                    stored,
                    tiles,
                    slots,
                    self.artwork.look.into(),
                    self.view,
                    self.model,
                    self.page.into(),
                )
            })
            .map_err(|error| explained(&error))
    }
}

fn stored_tiles(symmetry: &Symmetry, tiles: &Tiles) -> Result<escher_project::Tiles, String> {
    Ok(match tiles {
        Tiles::Basic(chosen) => {
            let coloured = symmetry.colouring_or(chosen.as_ref());
            escher_project::Tiles::Colouring(match coloured.number() {
                1 => TileColouring::One,
                2 => TileColouring::Parity,
                _ => {
                    let found = coloured.chosen().clone();
                    let found = found.resolve(&symmetry.domain, SearchBudget::DEFAULT);
                    let found = found.map_err(|error| explained(&error))?;
                    TileColouring::Found(FoundResult::new(&found))
                }
            })
        }
        Tiles::Polygons {
            tiling,
            arrangement,
        } => escher_project::Tiles::Polygons {
            marks: tiling.marks(),
            arrangement: match arrangement {
                Arrangement::Upright => StoredArrangement::Upright,
                Arrangement::Plain { kept } => StoredArrangement::Plain {
                    kept: kept.as_ref().map(stored_arrangement),
                },
                Arrangement::Found(found) => StoredArrangement::Found(stored_arrangement(found)),
            },
        },
    })
}

fn stored_arrangement(found: &FoundArrangement) -> escher_project::FoundArrangement {
    let result = FoundResult::new(found.arrangement().colouring());
    match found {
        FoundArrangement::Arranged(_) => escher_project::FoundArrangement::Arranged(result),
        FoundArrangement::Upright(_) => escher_project::FoundArrangement::Upright(result),
    }
}

impl Session {
    fn present_document(&self) -> Document {
        Document {
            artwork: self.artwork.clone(),
            view: self.view,
            model: self.model,
            page: self.page,
        }
    }

    pub(crate) fn document(&self) -> Option<Document> {
        self.artwork.symmetry.as_ref()?;
        Some(self.present_document())
    }

    pub(super) fn start_document(&mut self) {
        let Setup {
            look,
            view,
            model,
            page,
        } = Setup::default();
        let mut untouched = Artwork {
            symmetry: self.artwork.symmetry.clone(),
            tiles: self.artwork.tiles.clone(),
            look,
            ..Artwork::new()
        };
        untouched.settle();
        self.saved = Saved::As(Box::new(Document {
            artwork: untouched,
            view,
            model,
            page,
        }));
    }

    pub(crate) fn has_unsaved_work(&self) -> bool {
        match &self.saved {
            Saved::Nothing => false,
            Saved::As(saved) => !self.has_same_work(saved),
            Saved::Never => true,
        }
    }

    pub(crate) fn has_same_work(&self, document: &Document) -> bool {
        self.present_document().has_same_work_as(document)
    }

    pub(crate) fn document_number(&self) -> u64 {
        self.document_number
    }

    pub(crate) fn mark_saved(&mut self, document: Document) {
        self.saved = Saved::As(Box::new(document));
    }

    pub(super) fn shared(&self, picture: Picture) -> Rc<Picture> {
        let saved = self
            .saved
            .document()
            .into_iter()
            .flat_map(|saved| saved.artwork.slots.all());
        let mut known = self.artwork.slots.all().chain(saved);
        let same = known.find_map(|slot| slot.picture.as_ref().filter(|known| ***known == picture));
        match same {
            Some(same) => Rc::clone(same),
            None => Rc::new(picture),
        }
    }

    pub(crate) fn replace(&mut self, contents: Contents, standing: Standing) {
        let Contents {
            symmetry,
            tiles,
            searched,
            slots,
            setup:
                Setup {
                    look,
                    view,
                    model,
                    page,
                },
            missing,
        } = contents;
        self.document_number += 1;
        self.history = History::default();
        self.requests.forget_all();
        self.problems.clear();
        self.artwork = Artwork {
            symmetry: Some(Arc::new(symmetry)),
            tiles,
            slots: Slots::from(slots.into_iter().map(Slot::from).collect::<Vec<_>>()),
            look,
        };
        self.model = model;
        self.ring = RingMemory::default();
        self.frame_problem = None;
        self.page = page;
        self.selected = 0;
        self.start_symmetry(view);
        if let Some(finding) = searched {
            self.receive_choices(finding);
        }
        self.missing = missing;
        self.saved = match standing {
            Standing::Saved => Saved::As(Box::new(self.present_document())),
            Standing::Recovered => Saved::Never,
        };
    }
}

impl From<LoadedSlot> for Slot {
    fn from(loaded: LoadedSlot) -> Self {
        let LoadedSlot {
            colour,
            picture,
            placement,
        } = loaded;
        Self {
            colour,
            picture: picture.map(|picture| Rc::new(picture.into())),
            placement,
        }
    }
}

#[cfg(test)]
mod tests {
    use escher_project::{FoundArrangement, Project, StoredArrangement, Tiles};
    use escher_render::{Colour, HyperbolicModel, PicturePlacement, Shading, View};
    use glam::{DVec2, DVec3};

    use crate::look::Look;
    use crate::page::{Page, Shape};
    use crate::project::Missing;
    use crate::project::tests::contents;
    use crate::session::tests::{arrange, put_picture, search, session, symmetry};
    use crate::session::{Action, Known, Message, NextTiles, Session, Standing};

    type Edit = fn(&mut Session);

    fn change(session: &mut Session, change: impl FnOnce(&mut Session)) {
        session.act(Action::Single, change);
    }

    fn save(session: &mut Session) -> Project {
        let document = session.document().expect("a symmetry is applied");
        let project = document.to_project();
        session.mark_saved(document);
        project.expect("the document fits a project")
    }

    fn choose_arrangement(session: &mut Session, number: u8, place: usize) {
        session.watch_tiles_panel(true);
        change(session, |session| session.select_number(number));
        while session.known(number) == Known::Searching {
            search(session);
        }
        change(session, |session| session.choose(place));
    }

    fn mixed_tiling(session: &Session) -> usize {
        let tilings = &session.symmetry().expect("a symmetry is applied").tilings;
        let mixed = |tiling: &&escher_scene::PolygonTiling| tiling.has_several_kinds();
        let mixed = tilings.iter().find(mixed).expect("a tiling is mixed");
        let place = tilings.iter().position(|tiling| tiling == mixed);
        place.expect("the tiling is listed")
    }

    fn reopened(project: &Project) -> Session {
        let mut session = session("*442");
        put_picture(&mut session, 1);
        session.replace(
            contents(project).expect("the project opens"),
            Standing::Saved,
        );
        session
    }

    #[test]
    fn every_change_of_the_work_sets_the_mark_and_undo_clears_it() {
        let changes: [(&str, &str, Edit); 7] = [
            ("colour", "*2222", |session| session.paint(Colour::BLACK)),
            ("picture", "*2222", |session| put_picture(session, 0)),
            ("placement", "*2222", |session| {
                put_picture(session, 0);
                let placement = PicturePlacement::new(DVec2::ZERO, 0.5, 1.0);
                session.place_selected(placement.ok());
            }),
            ("look", "*2222", |session| {
                session.set_look(Look {
                    shading: Shading::Phong,
                    background: Colour::from_srgb8(1, 2, 3),
                    ..session.look()
                });
            }),
            ("tiles", "*732", |session| session.choose_tiles(Some(0))),
            ("shape", "*2222", |session| session.set_shape_value(0, 1.5)),
            ("symmetry", "*2222", |session| {
                session.receive_symmetry(symmetry("*632"));
            }),
        ];
        for (name, text, act) in changes {
            let mut session = session(text);
            assert!(!session.has_unsaved_work(), "{name}");
            change(&mut session, act);
            assert!(session.has_unsaved_work(), "{name}");
            assert!(session.undo(), "{name}");
            assert!(!session.has_unsaved_work(), "{name}");
            assert!(session.redo(), "{name}");
            assert!(session.has_unsaved_work(), "{name}");
            save(&mut session);
            assert!(!session.has_unsaved_work(), "{name}");
            assert!(session.undo(), "{name}");
            assert!(session.has_unsaved_work(), "{name}");
        }
    }

    #[test]
    fn view_is_no_work_and_the_model_and_the_page_are() {
        let mut session = session("*642");
        let turned = View::new(DVec3::Z, 1.0, 2.0).expect("the view is valid");
        session.replace_view(turned);
        assert!(!session.has_unsaved_work());
        session.choose_model(HyperbolicModel::HalfPlane);
        assert!(session.has_unsaved_work());
        session.choose_model(HyperbolicModel::Disk);
        assert!(!session.has_unsaved_work());
        session.set_page(Page {
            samples: 8,
            ..Page::default()
        });
        assert!(session.has_unsaved_work());
    }

    #[test]
    fn upright_pictures_and_each_of_their_turnings_are_different_work() {
        let mut session = session("*732");
        change(&mut session, |session| session.choose_tiles(Some(0)));
        change(&mut session, |session| put_picture(session, 0));
        let project = save(&mut session);
        let stored = |project: &Project| match project.tiles() {
            Tiles::Polygons { arrangement, .. } => arrangement.clone(),
            Tiles::Colouring(_) => panic!("the polygons are stored"),
        };
        assert_eq!(stored(&project), StoredArrangement::Upright);
        choose_arrangement(&mut session, 1, 0);
        assert!(!session.has_unsaved_work());
        change(&mut session, |session| session.choose_turning(2));
        assert!(session.has_unsaved_work());
        let turned = save(&mut session);
        assert!(matches!(
            stored(&turned),
            StoredArrangement::Found(FoundArrangement::Arranged(_))
        ));
        let mut opened = reopened(&turned);
        assert_eq!(opened.message(), Message::None);
        assert_eq!(save(&mut opened), turned);
        opened.watch_tiles_panel(true);
        assert_eq!(opened.chosen_turning(), Some(2));
    }

    #[test]
    fn several_upright_pictures_open_as_they_were_also_behind_plain_colours() {
        let mut session = session("*632");
        change(&mut session, |session| session.choose_tiles(Some(2)));
        choose_arrangement(&mut session, 3, 0);
        put_picture(&mut session, 2);
        for turning in [0, 1] {
            change(&mut session, |session| session.choose_turning(turning));
            for is_plain in [false, true] {
                change(&mut session, |session| {
                    session.choose_plain_polygons(is_plain);
                });
                let project = save(&mut session);
                let Tiles::Polygons { arrangement, .. } = project.tiles() else {
                    panic!("the polygons are stored");
                };
                let (StoredArrangement::Found(found)
                | StoredArrangement::Plain { kept: Some(found) }) = arrangement
                else {
                    panic!("an arrangement is stored: {arrangement:?}");
                };
                assert_eq!(matches!(found, FoundArrangement::Upright(_)), turning == 0);
                let mut opened = reopened(&project);
                assert_eq!(opened.message(), Message::None);
                assert_eq!(save(&mut opened), project);
                change(&mut opened, |session| session.choose_plain_polygons(false));
                opened.watch_tiles_panel(true);
                assert_eq!(opened.chosen_turning(), Some(turning));
                assert_eq!(opened.slots().active(), 3);
            }
            change(&mut session, |session| session.choose_plain_polygons(false));
        }
    }

    #[test]
    fn stored_arrangement_that_is_not_valid_opens_unchanged() {
        for is_plain in [false, true] {
            let mut session = session("*632");
            arrange(&mut session, 3, 3);
            change(&mut session, |session| {
                session.choose_plain_polygons(is_plain);
            });
            let project = save(&mut session);
            let mut opened = reopened(&project);
            assert_eq!(opened.message(), Message::None);
            assert_eq!(save(&mut opened), project);
            opened.watch_tiles_panel(true);
            assert_eq!(opened.has_unlisted_arrangement(), !is_plain);
            change(&mut opened, |session| session.choose_plain_polygons(false));
            assert_eq!(opened.slots().active(), 3);
        }
    }

    #[test]
    fn change_after_the_start_of_a_save_stays_unsaved() {
        let mut session = session("*642");
        change(&mut session, |session| session.paint(Colour::BLACK));
        let document = session.document().expect("a symmetry is applied");
        change(&mut session, |session| session.paint(Colour::WHITE));
        session.mark_saved(document);
        assert!(session.has_unsaved_work());
        assert!(session.undo());
        assert!(!session.has_unsaved_work());
    }

    #[test]
    fn picture_that_is_opened_again_shares_the_file_of_the_saved_one() {
        let mut session = session("*642");
        change(&mut session, |session| put_picture(session, 0));
        save(&mut session);
        let file = |session: &Session| {
            let slot = session.slots().stored().into_iter().next();
            let picture = slot.and_then(|slot| slot.picture);
            std::sync::Arc::clone(&picture.expect("the slot has a picture").file)
        };
        let saved = file(&session);
        change(&mut session, Session::remove_picture);
        assert!(session.has_unsaved_work());
        change(&mut session, |session| put_picture(session, 0));
        assert!(std::sync::Arc::ptr_eq(&file(&session), &saved));
        assert!(!session.has_unsaved_work());
    }

    #[test]
    fn opened_project_is_the_document_that_was_saved() {
        let edits: [(&str, Edit); 6] = [
            ("*2222", |session| {
                change(session, |session| session.set_shape_value(0, 1.5));
                change(session, |session| put_picture(session, 1));
                let placement = PicturePlacement::new(DVec2::new(0.1, -0.2), 0.5, 1.0);
                change(session, |session| session.place_selected(placement.ok()));
            }),
            ("*442", |session| choose_arrangement(session, 4, 2)),
            ("*442", |session| choose_arrangement(session, 1, 0)),
            ("*732", |session| {
                change(session, |session| session.choose_tiles(Some(0)));
                change(session, |session| put_picture(session, 0));
            }),
            ("*442", |session| {
                change(session, |session| session.choose_tiles(Some(0)));
                choose_arrangement(session, 8, 3);
                assert_eq!(session.slots().active(), 8);
            }),
            ("*642", |session| {
                session.set_look(Look {
                    border: 0.01,
                    ..session.look()
                });
                session.choose_model(HyperbolicModel::Klein);
                session.choose_shape(Shape::Ratio(3, 2));
                session.replace_view(View::new(DVec3::Z, 1.0, 2.0).expect("the view is valid"));
            }),
        ];
        for (text, edit) in edits {
            let mut session = session(text);
            edit(&mut session);
            let project = save(&mut session);
            let mut opened = reopened(&project);
            assert!(!opened.has_unsaved_work(), "{text}");
            assert!(!opened.can_undo(), "{text}");
            assert_eq!(opened.message(), Message::None, "{text}");
            assert_eq!(opened.view(), session.view(), "{text}");
            assert_eq!(save(&mut opened), project, "{text}");
        }
    }

    #[test]
    fn search_of_an_opening_is_not_repeated_for_the_previews() {
        for (text, tiling, number) in [("*442", None, 4), ("*442", Some(0), 8)] {
            let mut session = session(text);
            if let Some(tiling) = tiling {
                change(&mut session, |session| session.choose_tiles(Some(tiling)));
            }
            choose_arrangement(&mut session, number, 0);
            let listed = session.known(number);
            assert!(matches!(listed, Known::Listed(_)), "{text}");
            let opened = reopened(&save(&mut session));
            assert_eq!(opened.known(number), listed, "{text}");
        }
    }

    #[test]
    fn arrangement_behind_plain_colours_is_work_and_returns_with_the_project() {
        let mut session = session("*632");
        let mixed = mixed_tiling(&session);
        change(&mut session, |session| session.choose_tiles(Some(mixed)));
        change(&mut session, |session| session.choose_plain_polygons(true));
        let plain = save(&mut session);
        change(&mut session, |session| session.choose_plain_polygons(false));
        save(&mut session);
        session.watch_tiles_panel(true);
        for (number, place) in session
            .numbers()
            .into_iter()
            .flat_map(|number| (0..3).map(move |place| (number, place)))
        {
            choose_arrangement(&mut session, number, place);
            if session.has_unsaved_work() {
                break;
            }
        }
        assert!(session.has_unsaved_work());
        change(&mut session, |session| session.choose_plain_polygons(true));
        let kept = save(&mut session);
        assert!(!kept.has_same_work_as(&plain));
        let mut opened = reopened(&kept);
        assert_eq!(save(&mut opened), kept);
        change(&mut opened, |session| session.choose_plain_polygons(false));
        change(&mut session, |session| session.choose_plain_polygons(false));
        assert_eq!(save(&mut opened), save(&mut session));
    }

    #[test]
    fn unknown_colouring_opens_as_the_default_with_a_message() {
        let mut other = session("*333");
        choose_arrangement(&mut other, 3, 0);
        put_picture(&mut other, 2);
        let coloured = save(&mut other);
        let mut tiled = session("*442");
        change(&mut tiled, |session| session.choose_tiles(Some(0)));
        choose_arrangement(&mut tiled, 8, 0);
        put_picture(&mut tiled, 7);
        let arranged = save(&mut tiled);
        let Tiles::Polygons {
            marks,
            arrangement: StoredArrangement::Found(found),
        } = arranged.tiles()
        else {
            panic!("no arrangement is stored: {:?}", arranged.tiles());
        };
        let kept = Tiles::Polygons {
            marks: *marks,
            arrangement: StoredArrangement::Plain {
                kept: Some(found.clone()),
            },
        };
        for (project, tiles, missing) in [
            (&coloured, coloured.tiles(), Missing::Colouring),
            (&arranged, arranged.tiles(), Missing::Arrangement),
            (&arranged, &kept, Missing::KeptArrangement),
        ] {
            let stored = escher_project::Symmetry::new(symmetry("*542").signature, Vec::new());
            let project = Project::new(
                stored.expect("the signature has no shape"),
                tiles.clone(),
                project.slots().to_vec(),
                project.look(),
                project.view(),
                project.model(),
                project.page(),
            );
            let project = project.expect("the parts fit together");
            let mut opened = reopened(&project);
            assert_eq!(opened.message(), Message::Missing(missing));
            assert!(!opened.has_unsaved_work(), "{missing:?}");
            assert_eq!(save(&mut opened).slots(), project.slots(), "{missing:?}");
            change(&mut opened, |session| session.choose_tiles(Some(1)));
            assert_ne!(opened.message(), Message::Missing(missing));
        }
    }

    #[test]
    fn opening_withdraws_what_was_asked_for_before() {
        let project = save(&mut session("*732"));
        let mut session = session("*442");
        let picture = session.open_picture(0).expect("the slot exists");
        let asked = session.ask_symmetry(NextTiles::Same);
        session.replace(
            contents(&project).expect("the project opens"),
            Standing::Saved,
        );
        assert!(!session.accept_answer(asked));
        assert!(!session.awaits_symmetry());
        let late = crate::slots::Picture::grey("late.png");
        session.receive_picture(0, picture, Ok(late));
        assert!(!session.has_unsaved_work());
    }

    #[test]
    fn hidden_slots_are_stored_when_they_hold_work() {
        let mut session = session("*442");
        choose_arrangement(&mut session, 4, 0);
        let plain = save(&mut session);
        assert_eq!(plain.slots().len(), 4);
        choose_arrangement(&mut session, 1, 0);
        assert_eq!(save(&mut session).slots().len(), 1);
        choose_arrangement(&mut session, 4, 0);
        put_picture(&mut session, 3);
        choose_arrangement(&mut session, 1, 0);
        let project = save(&mut session);
        assert_eq!(project.slots().len(), 4);
        let mut opened = reopened(&project);
        choose_arrangement(&mut opened, 4, 0);
        assert!(
            opened
                .slots()
                .listed()
                .nth(3)
                .is_some_and(|(_, slot)| slot.picture.is_some())
        );
    }
}
