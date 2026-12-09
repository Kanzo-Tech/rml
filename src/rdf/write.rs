//! Writing a mapping as its graph: in RML-Core, and in R2RML for a mapping R2RML can say.
//!
//! Constant-valued term maps are written with the shortcut properties of
//! RML-Core §8.1.1 (`rml:predicate`, `rml:object`, `rml:datatype`,
//! `rml:language`) and the others as term maps; the parser reads both. Every
//! logical source names its `rml:source` (RML-IO §3.1), a blank `rml:Source`
//! when the mapping names none. Annotations follow as plain triples about the
//! IRIs they annotate (§3.2).
//!
//! **R2RML** (W3C Recommendation, 27 September 2012) is the same graph in the
//! `rr:` vocabulary, with a logical table (§5) for the logical source: a
//! table is `rr:tableName`, a query `rr:sqlQuery` with `rr:sqlVersion
//! rr:SQL2008`, and a reference is `rr:column` (§6.2). What R2RML cannot say is
//! refused rather than dropped: a language map by reference (its language is a
//! constant, `rr:language`, §7.4), `rml:baseIRI` (R2RML's base IRI is the
//! processor's, §11.2), a named `rml:source` (a logical table is the
//! database's) and `rml:UnsafeIRI`.

use crate::Error;
use crate::ast::{
    Constant, Expression, Iterable, LanguageMap, Literal, LiteralKind, Mapping, Node, ObjectMap, TermMap, TermType,
};
use crate::vocab::{self, R2RML, rdf, rml, term as t, xsd};
use oxrdf::{BlankNode, Literal as RdfLiteral, NamedNode, NamedOrBlankNode, Term, Triple};
use oxttl::TurtleSerializer;
use std::collections::HashMap;

/// The mapping as Turtle (RML-Core §3.3), prefixed `rml:`, `rdf:` and `xsd:`.
/// The text is the same for the same mapping: blank nodes are numbered in the
/// order they are written, and each subject's triples are written together.
///
/// With a `base`, the text declares it (`@base`) and every IRI that is a
/// fragment of it is written as that fragment: a triples map named
/// `<{base}#Person>` is written `<#Person>`, which a reader resolves against the
/// base the text declares. Every other IRI is written absolute.
pub fn write_turtle(mapping: &Mapping, base: Option<&str>) -> Result<String, Error> {
    turtle(Writer::run(mapping, Vocabulary::Rml)?, ("rml", vocab::RML), base)
}

/// The mapping as R2RML in Turtle, prefixed `rr:`, `rdf:` and `xsd:`, as
/// [`write_turtle`] writes RML-Core. A mapping R2RML cannot say is refused
/// ([`Error::Unsupported`]).
pub fn write_r2rml(mapping: &Mapping, base: Option<&str>) -> Result<String, Error> {
    turtle(Writer::run(mapping, Vocabulary::R2rml)?, ("rr", R2RML), base)
}

fn turtle(triples: Vec<Triple>, vocabulary: (&str, &str), base: Option<&str>) -> Result<String, Error> {
    let graph_error = |e: &dyn std::fmt::Display| Error::Graph(e.to_string());
    // Only a fragment of the base document is written relative to it (`<#Person>`, RFC 3986
    // §4.4, a same-document reference): every other IRI stays absolute, as it is clearest.
    let triples: Vec<Triple> = match base {
        None => triples,
        Some(base) => {
            oxrdf::NamedNode::new(base).map_err(|e| graph_error(&e))?;
            let local = |iri: &NamedNode| match iri.as_str().strip_prefix(base) {
                Some(fragment) if fragment.starts_with('#') => NamedNode::new_unchecked(fragment),
                _ => iri.clone(),
            };
            triples
                .into_iter()
                .map(|t| {
                    let subject = match t.subject {
                        NamedOrBlankNode::NamedNode(n) => local(&n).into(),
                        b => b,
                    };
                    let object = match t.object {
                        Term::NamedNode(n) => local(&n).into(),
                        o => o,
                    };
                    Triple::new(subject, t.predicate, object)
                })
                .collect()
        },
    };
    let mut order: Vec<&NamedOrBlankNode> = Vec::new();
    let mut by_subject: HashMap<&NamedOrBlankNode, Vec<&Triple>> = HashMap::new();
    for triple in &triples {
        let group = by_subject.entry(&triple.subject).or_default();
        if group.is_empty() {
            order.push(&triple.subject);
        }
        group.push(triple);
    }
    let mut serializer = TurtleSerializer::new();
    for (alias, namespace) in [vocabulary, ("rdf", vocab::RDF), ("xsd", vocab::XSD)] {
        serializer = serializer.with_prefix(alias, namespace).map_err(|e| graph_error(&e))?;
    }
    let mut out = serializer.for_writer(Vec::new());
    for subject in order {
        for triple in &by_subject[subject] {
            out.serialize_triple(*triple).map_err(|e| graph_error(&e))?;
        }
    }
    let bytes = out.finish().map_err(|e| graph_error(&e))?;
    let text = String::from_utf8(bytes).map_err(|e| graph_error(&e))?;
    Ok(match base {
        Some(base) => format!("@base <{base}> .\n{text}"),
        None => text,
    })
}

/// The mapping built into a new graph. A mapping that is not valid
/// ([`Mapping::validate`]) is refused.
pub fn write(mapping: &Mapping) -> Result<oxrdf::Graph, Error> {
    Ok(Writer::run(mapping, Vocabulary::Rml)?.iter().collect())
}

/// The vocabulary a mapping is written in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Vocabulary {
    Rml,
    R2rml,
}

/// The triples of the mapping graph, in the order they are written.
struct Writer {
    vocabulary: Vocabulary,
    triples: Vec<Triple>,
    blanks: HashMap<String, BlankNode>,
    next: usize,
}

impl Writer {
    fn run(mapping: &Mapping, vocabulary: Vocabulary) -> Result<Vec<Triple>, Error> {
        mapping.validate()?;
        let mut w = Writer {
            vocabulary,
            triples: Vec::new(),
            blanks: HashMap::new(),
            next: 0,
        };
        for m in &mapping.triples_maps {
            w.triples_map(m)?;
        }
        for a in &mapping.annotations {
            let object = w.constant(&a.object)?;
            w.put(&a.subject.clone().into(), a.predicate.clone(), object);
        }
        Ok(w.triples)
    }

    fn subject(&mut self, node: &Node) -> NamedOrBlankNode {
        match node {
            Node::Iri(iri) => iri.clone().into(),
            Node::Blank(label) => {
                if let Some(b) = self.blanks.get(label) {
                    return b.clone().into();
                }
                let b = self.fresh();
                self.blanks.insert(label.clone(), b.clone());
                b.into()
            },
        }
    }

    /// A blank node no other in the graph has: `b0`, `b1`, … A label read from
    /// a mapping is only an identity inside one value ([`Node::Blank`]), so it
    /// is not reused.
    fn fresh(&mut self) -> BlankNode {
        let b = BlankNode::new_unchecked(format!("b{}", self.next));
        self.next += 1;
        b
    }

    fn put(&mut self, s: &NamedOrBlankNode, p: NamedNode, o: Term) {
        self.triples.push(Triple::new(s.clone(), p, o));
    }

    /// The term `{local}` of the vocabulary written: `rml:{local}`, or its R2RML
    /// counterpart, which has the same local name but for a reference
    /// (`rr:column`).
    fn term(&self, local: &str) -> NamedNode {
        match self.vocabulary {
            Vocabulary::Rml => rml(local),
            Vocabulary::R2rml if local == t::P_REFERENCE => vocab::rr("column"),
            Vocabulary::R2rml => vocab::rr(local),
        }
    }

    /// `s {vocabulary}:{property} <iri>`.
    fn iri(&mut self, s: &NamedOrBlankNode, property: &str, iri: &NamedNode) {
        let p = self.term(property);
        self.put(s, p, iri.clone().into())
    }

    /// `s {vocabulary}:{property} "text"`.
    fn text(&mut self, s: &NamedOrBlankNode, property: &str, text: &str) {
        let p = self.term(property);
        self.put(s, p, RdfLiteral::new_simple_literal(text).into())
    }

    /// A new blank node `o`, and `s {vocabulary}:{property} o`.
    fn child(&mut self, s: &NamedOrBlankNode, property: &str) -> NamedOrBlankNode {
        let o: NamedOrBlankNode = self.fresh().into();
        let p = self.term(property);
        self.put(s, p, o.clone().into());
        o
    }

    fn typed(&mut self, s: &NamedOrBlankNode, class: &str) {
        let c = self.term(class);
        self.put(s, rdf("type"), c.into())
    }

    /// Refuses, in R2RML, what R2RML cannot say.
    fn r2rml_refuses(&self, at: &crate::ast::TriplesMap, what: &str) -> Result<(), Error> {
        match self.vocabulary {
            Vocabulary::Rml => Ok(()),
            Vocabulary::R2rml => Err(Error::unsupported(&at.id.to_string(), &format!("{what} in R2RML"))),
        }
    }

    fn constant(&mut self, c: &Constant) -> Result<Term, Error> {
        Ok(match c {
            Constant::Iri(iri) => iri.clone().into(),
            Constant::Literal(l) => concrete(l)?.into(),
        })
    }

    fn triples_map(&mut self, m: &crate::ast::TriplesMap) -> Result<(), Error> {
        let s = self.subject(&m.id);
        self.typed(&s, t::TRIPLES_MAP);
        if let Some(base) = &m.base_iri {
            self.r2rml_refuses(m, "rml:baseIRI")?;
            self.iri(&s, t::P_BASE_IRI, base);
        }

        if self.vocabulary == Vocabulary::R2rml {
            // R2RML §5: a logical table, the database's; a table by name, or a query.
            if m.logical_source.source.is_some() {
                self.r2rml_refuses(m, "a named rml:source")?;
            }
            let table = self.child(&s, t::R_LOGICAL_TABLE);
            match &m.logical_source.iterable {
                Iterable::Sql2008Table(name) => self.text(&table, t::R_TABLE_NAME, name),
                Iterable::Sql2008Query(query) => {
                    self.text(&table, t::R_SQL_QUERY, query);
                    self.iri(&table, t::R_SQL_VERSION, &vocab::rr(t::R_SQL2008));
                },
            }
        } else {
            let source = self.child(&s, t::P_LOGICAL_SOURCE);
            self.typed(&source, t::LOGICAL_SOURCE);
            match &m.logical_source.source {
                Some(iri) => self.iri(&source, t::P_SOURCE, iri),
                None => {
                    let anonymous = self.child(&source, t::P_SOURCE);
                    self.typed(&anonymous, t::SOURCE);
                },
            }
            let (formulation, iterator) = match &m.logical_source.iterable {
                Iterable::Sql2008Table(name) => (t::SQL2008_TABLE, name),
                Iterable::Sql2008Query(query) => (t::SQL2008_QUERY, query),
            };
            self.iri(&source, t::P_REFERENCE_FORMULATION, &rml(formulation));
            self.text(&source, t::P_ITERATOR, iterator);
        }

        let subject_map = self.child(&s, t::P_SUBJECT_MAP);
        self.term_map(m, &subject_map, &m.subject_map.term)?;
        for class in &m.subject_map.classes {
            self.iri(&subject_map, t::P_CLASS, class);
        }

        for pom in &m.predicate_object_maps {
            let p = self.child(&s, t::P_PREDICATE_OBJECT_MAP);
            for predicate in &pom.predicates {
                match &predicate.expression {
                    Expression::Constant(Constant::Iri(iri)) => self.iri(&p, t::P_PREDICATE, iri),
                    _ => {
                        let map = self.child(&p, t::P_PREDICATE_MAP);
                        self.term_map(m, &map, predicate)?;
                    },
                }
            }
            for object in &pom.objects {
                match object {
                    ObjectMap::Term(TermMap {
                        expression: Expression::Constant(c),
                        ..
                    }) => {
                        let o = self.constant(c)?;
                        let object = self.term(t::P_OBJECT);
                        self.put(&p, object, o);
                    },
                    ObjectMap::Term(map) => {
                        let o = self.child(&p, t::P_OBJECT_MAP);
                        self.term_map(m, &o, map)?;
                    },
                    ObjectMap::Reference(r) => {
                        let o = self.child(&p, t::P_OBJECT_MAP);
                        let parent = self.subject(&r.parent);
                        let property = self.term(t::P_PARENT_TRIPLES_MAP);
                        self.put(&o, property, parent.into());
                        for jc in &r.join_conditions {
                            let j = self.child(&o, t::P_JOIN_CONDITION);
                            self.text(&j, t::P_CHILD, &jc.child);
                            self.text(&j, t::P_PARENT, &jc.parent);
                        }
                    },
                }
            }
        }
        Ok(())
    }

    /// The properties of a term map on `node`, a term map of triples map `m`.
    fn term_map(&mut self, m: &crate::ast::TriplesMap, node: &NamedOrBlankNode, map: &TermMap) -> Result<(), Error> {
        match &map.expression {
            Expression::Constant(c) => {
                let o = self.constant(c)?;
                let property = self.term(t::P_CONSTANT);
                self.put(node, property, o);
            },
            Expression::Reference(column) => self.text(node, t::P_REFERENCE, column),
            Expression::Template(template) => self.text(node, t::P_TEMPLATE, &template.to_string()),
        }
        if let Some(term_type) = map.term_type {
            let local = match term_type {
                TermType::Iri => t::IRI,
                TermType::UnsafeIri => {
                    self.r2rml_refuses(m, "rml:UnsafeIRI")?;
                    t::UNSAFE_IRI
                },
                TermType::BlankNode => t::BLANK_NODE,
                TermType::Literal => t::LITERAL,
            };
            let term_type = self.term(local);
            self.iri(node, t::P_TERM_TYPE, &term_type);
        }
        if let Some(datatype) = &map.datatype {
            self.iri(node, t::P_DATATYPE, datatype);
        }
        match &map.language {
            None => {},
            Some(LanguageMap::Constant(tag)) => self.text(node, t::P_LANGUAGE, tag),
            Some(LanguageMap::Reference(column)) => {
                self.r2rml_refuses(m, "a language map by reference")?;
                let language = self.child(node, t::P_LANGUAGE_MAP);
                self.text(&language, t::P_REFERENCE, column);
            },
        }
        Ok(())
    }
}

fn concrete(l: &Literal) -> Result<RdfLiteral, Error> {
    Ok(match &l.kind {
        LiteralKind::Language(tag) => RdfLiteral::new_language_tagged_literal(&l.lexical_form, tag)
            .map_err(|e| Error::invalid(&l.lexical_form, &e.to_string()))?,
        LiteralKind::Datatype(d) if *d == xsd("string") => RdfLiteral::new_simple_literal(&l.lexical_form),
        LiteralKind::Datatype(d) => RdfLiteral::new_typed_literal(&l.lexical_form, d.clone()),
    })
}
