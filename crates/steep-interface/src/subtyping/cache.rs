use std::{cell::RefCell, rc::Rc};

use rbs_definition::collections::HashMap;

use crate::{
    subtyping::{relation::Relation, result::SubtypingResult},
    types::{Type, is_fresh_variable_name},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CacheKey {
    pub relation: Relation<Type>,
    pub self_type: Option<Type>,
    pub instance_type: Option<Type>,
    pub class_type: Option<Type>,
    pub bounds: Vec<(String, Type)>,
}

#[derive(Default)]
pub struct Cache {
    results: RefCell<HashMap<CacheKey, Rc<SubtypingResult>>>,
    results_of_checked_file: RefCell<HashMap<CacheKey, Rc<SubtypingResult>>>,
}

impl Cache {
    pub fn get(&self, key: &CacheKey) -> Option<Rc<SubtypingResult>> {
        self.results
            .borrow()
            .get(key)
            .or(self.results_of_checked_file.borrow().get(key))
            .cloned()
    }

    // Why not share every failure between files: an equal relation whose union is written in
    // another order takes the trace of the cached failure in the messages of diagnostics, and
    // then they would depend on the files that the thread has checked before.
    pub fn insert(&self, key: CacheKey, result: Rc<SubtypingResult>) {
        let has_ordered_trace = !result.is_success() && key.relation_equals_one_in_another_order();
        let (results, other_results) = if has_ordered_trace || key.mentions_fresh_variable() {
            (&self.results_of_checked_file, &self.results)
        } else {
            (&self.results, &self.results_of_checked_file)
        };
        other_results.borrow_mut().remove(&key);
        results.borrow_mut().insert(key, result);
    }

    pub fn forget_checked_file(&self) {
        self.results_of_checked_file.borrow_mut().clear();
    }
}

impl CacheKey {
    fn relation_equals_one_in_another_order(&self) -> bool {
        self.relation.sub_type.equals_type_in_another_order()
            || self.relation.super_type.equals_type_in_another_order()
    }

    fn mentions_fresh_variable(&self) -> bool {
        [&self.relation.sub_type, &self.relation.super_type]
            .into_iter()
            .chain(&self.self_type)
            .chain(&self.instance_type)
            .chain(&self.class_type)
            .chain(self.bounds.iter().map(|(_, bound)| bound))
            .any(Type::mentions_fresh_variable)
            || self
                .bounds
                .iter()
                .any(|(name, _)| is_fresh_variable_name(name))
    }
}
