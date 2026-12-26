use super::{Definition, Resolver, lookup, v2};
use parameters::{Design, Diagnostic};

/// Only resolvers with a snapshot editor can admit replacement designs.
pub trait Snapshots: Resolver {
    fn check_snapshot(part: &Design) -> Result<(), Diagnostic>;
}

impl<R: Snapshots> v2::Document<R> {
    /// Stage a snapshot edit without allocating anything in the owner's session.
    /// The caller publishes this whole candidate or discards it.
    pub fn edit_snapshot(
        &self,
        occurrence: &str,
        fork: bool,
        part: Design,
    ) -> Result<Self, Vec<Diagnostic>> {
        let invalid = || {
            vec![Diagnostic::error(
                "/instances",
                "assembly.snapshot",
                "Select a current shared part occurrence to fork.",
            )]
        };
        let mut next = self.clone();
        let index = self
            .instances
            .iter()
            .position(|o| o.id == occurrence)
            .ok_or_else(invalid)?;
        let mut id = self.instances[index].definition.clone();
        if fork {
            if self.instances.iter().filter(|o| o.definition == id).count() < 2 {
                return Err(invalid());
            }
            let mut def = self
                .definitions
                .iter()
                .find(|d| d.id == id)
                .ok_or_else(invalid)?
                .clone();
            id = (1..)
                .map(|i| format!("fork-{i}"))
                .find(|k| {
                    !self.definitions.iter().any(|d| d.id == *k)
                        && !self.instances.iter().any(|o| o.id == *k)
                })
                .unwrap();
            def.id = id.clone();
            next.instances[index].definition.clone_from(&id);
            next.definitions.push(def);
        }
        next.replaced(&id, part)
    }

    /// Strict value snapshot. No project identity, plan, or source file is retained.
    pub fn snapshot(part: Design) -> Result<Self, Vec<Diagnostic>> {
        R::check_snapshot(&part).map_err(|e| vec![e])?;
        let result = Self::new(
            vec![Definition {
                id: "body".into(),
                component: part,
                reference: false,
            }],
            vec![v2::Occurrence {
                id: "first".into(),
                name: "Part".into(),
                definition: "body".into(),
                translation: [0.; 3],
                rotation: [0.; 3],
                attachment: None,
            }],
        );
        result.resolve()?;
        Ok(result)
    }

    /// Check every consuming relationship before publication.
    pub fn replaced(&self, id: &str, part: Design) -> Result<Self, Vec<Diagnostic>> {
        R::check_snapshot(&part).map_err(|e| vec![e])?;
        // A typed caller can construct an unchecked document. Do not let
        // replacement erase an unsupported source version.
        self.resolve()?;
        let mut next = self.clone();
        let def = next
            .definitions
            .iter_mut()
            .find(|d| d.id == id && lookup::<R>(&d.component).is_some_and(|c| c.snapshot))
            .ok_or_else(|| {
                vec![Diagnostic::error(
                    "/definitions",
                    "assembly.snapshot",
                    "Select a solid-part definition.",
                )]
            })?;
        def.component = part;
        next.resolve()?;
        Ok(next)
    }
}
