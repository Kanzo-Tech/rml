//! Writing a mapping in R2RML, and with a base IRI: what is written, and what R2RML cannot say,
//! refused.

use oxrdf::NamedNode;
use rml::Error;
use rml::ast::*;
use rml::rdf::{write_r2rml, write_turtle};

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
fn r2rml_is_the_mapping_in_rr() {
    let text = write_r2rml(&people(), Some("http://example.com/mapping")).unwrap();
    println!("{text}");
    for expected in [
        "@base <http://example.com/mapping>",
        "<#Person> a rr:TriplesMap",
        "rr:tableName \"\\\"Person\\\"\"",
        "rr:sqlQuery \"SELECT \\\"src\\\", \\\"dst\\\" FROM \\\"knows\\\"\"",
        "rr:sqlVersion rr:SQL2008",
        "rr:column \"name\"",
        "rr:datatype xsd:integer",
        "rr:language \"es\"",
        "rr:template \"http://example.com/p/{dst}\"",
        "rr:termType rr:IRI",
        "rr:class <http://example.com/Person>",
        "rr:parentTriplesMap <#Knows>",
        "rr:child \"\\\"id\\\"\"",
        "rr:parent \"src\"",
    ] {
        assert!(text.contains(expected), "{expected} is not in\n{text}");
    }
    for absent in ["rml:", "logicalSource", "rr:reference", "rr:source"] {
        assert!(!text.contains(absent), "{absent} is in\n{text}");
    }
}

#[test]
fn the_text_is_a_function_of_the_mapping() {
    let m = people();
    assert_eq!(write_r2rml(&m, None).unwrap(), write_r2rml(&m, None).unwrap());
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

#[test]
fn what_r2rml_cannot_say_is_refused() {
    let refused = |m: Mapping, what: &str| match write_r2rml(&m, None) {
        Err(Error::Unsupported { what: w, .. }) => assert!(w.contains(what), "{w}"),
        other => panic!("{what}: {other:?}"),
    };
    let mut m = people();
    if let ObjectMap::Term(t) = &mut m.triples_maps[0].predicate_object_maps[2].objects[0] {
        t.language = Some(LanguageMap::Reference("lang".to_owned()));
    }
    write_turtle(&m, None).unwrap();
    refused(m, "a language map by reference");
    let mut m = people();
    m.triples_maps[0].base_iri = Some(iri("http://example.com/"));
    refused(m, "rml:baseIRI");
    let mut m = people();
    m.triples_maps[0].logical_source.source = Some(iri("http://example.com/db"));
    refused(m, "a named rml:source");
    let mut m = people();
    m.triples_maps[0].subject_map.term.term_type = Some(TermType::UnsafeIri);
    refused(m, "rml:UnsafeIRI");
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
    assert!(
        write_r2rml(&m, None)
            .unwrap()
            .contains("<http://purl.org/dc/terms/conformsTo>")
    );
}
