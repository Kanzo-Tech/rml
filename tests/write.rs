//! Writing a mapping as Turtle: the same text for the same mapping, a base IRI, annotations.

use oxrdf::NamedNode;
use rml::ast::*;
use rml::rdf::write_turtle;

fn iri(s: &str) -> NamedNode {
    NamedNode::new_unchecked(s)
}

fn reference(column: &str) -> TermMap {
    TermMap {
        expression: Expression::Reference(column.to_owned()),
        term_type: None,
        datatype: None,
        language: None,
    }
}

fn map(id: &str, iterable: Iterable, subject: TermMap, poms: Vec<PredicateObjectMap>) -> TriplesMap {
    TriplesMap {
        id: Node::Iri(iri(id)),
        base_iri: None,
        logical_source: LogicalSource { source: None, iterable },
        subject_map: SubjectMap {
            term: subject,
            classes: vec![iri("http://example.com/Person")],
        },
        predicate_object_maps: poms,
    }
}

fn pom(predicate: &str, object: ObjectMap) -> PredicateObjectMap {
    PredicateObjectMap {
        predicates: vec![TermMap::iri(iri(predicate))],
        objects: vec![object],
    }
}

/// Two triples maps over a table and a query: a column, a typed column, a column of one language,
/// a template subject and a reference to the other map by a join.
fn people() -> Mapping {
    let base = "http://example.com/mapping";
    let subject = |column: &str| TermMap {
        expression: Expression::Reference(column.to_owned()),
        term_type: Some(TermType::Iri),
        datatype: None,
        language: None,
    };
    let person = map(
        &format!("{base}#Person"),
        Iterable::Sql2008Table("\"Person\"".to_owned()),
        subject("\"id\""),
        vec![
            pom("http://example.com/name", ObjectMap::Term(reference("name"))),
            pom(
                "http://example.com/age",
                ObjectMap::Term(TermMap {
                    datatype: Some(iri("http://www.w3.org/2001/XMLSchema#integer")),
                    ..reference("age")
                }),
            ),
            pom(
                "http://example.com/label",
                ObjectMap::Term(TermMap {
                    language: Some(LanguageMap::Constant("es".to_owned())),
                    ..reference("label")
                }),
            ),
            pom(
                "http://example.com/knows",
                ObjectMap::Reference(RefObjectMap {
                    parent: Node::Iri(iri(&format!("{base}#Knows"))),
                    join_conditions: vec![JoinCondition {
                        child: "\"id\"".to_owned(),
                        parent: "src".to_owned(),
                    }],
                }),
            ),
        ],
    );
    let knows = map(
        &format!("{base}#Knows"),
        Iterable::Sql2008Query("SELECT \"src\", \"dst\" FROM \"knows\"".to_owned()),
        TermMap {
            expression: Expression::Template(Template::parse("http://example.com/p/{dst}").unwrap()),
            term_type: None,
            datatype: None,
            language: None,
        },
        Vec::new(),
    );
    Mapping {
        triples_maps: vec![person, knows],
        annotations: Vec::new(),
    }
}

#[test]
fn the_text_is_a_function_of_the_mapping() {
    let m = people();
    assert_eq!(write_turtle(&m, None).unwrap(), write_turtle(&m, None).unwrap());
}

#[test]
fn a_base_writes_the_iris_under_it_relative_to_it() {
    let m = people();
    let relative = write_turtle(&m, Some("http://example.com/mapping")).unwrap();
    assert!(relative.contains("<#Person> a rml:TriplesMap"), "{relative}");
    let back = rml::rdf::parse_turtle(&relative, None).unwrap();
    assert_eq!(back, m.clone().canonical());
    let absolute = write_turtle(&m, None).unwrap();
    assert!(absolute.contains("<http://example.com/mapping#Person>"), "{absolute}");
}

/// A triple about a triples map named by an IRI, outside RML's vocabulary, is an annotation:
/// written, and read back.
#[test]
fn a_triples_map_is_annotated() {
    let mut m = people();
    m.annotations.push(Annotation {
        subject: iri("http://example.com/mapping#Person"),
        predicate: iri("http://purl.org/dc/terms/conformsTo"),
        object: Constant::Iri(iri("http://example.com/shapes/Person")),
    });
    let text = write_turtle(&m, Some("http://example.com/mapping")).unwrap();
    assert!(
        text.contains("<http://purl.org/dc/terms/conformsTo> <http://example.com/shapes/Person>"),
        "{text}"
    );
    assert_eq!(rml::rdf::parse_turtle(&text, None).unwrap(), m.clone().canonical());
}
