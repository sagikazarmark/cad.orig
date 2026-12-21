//! Disposable registration exercise. Uses existing v2 components.
use crate::{Expansion,assembly::v2::Document};
use parameters::{Parameters,Design,Diagnostic};
use schemars::JsonSchema;
use serde::{Deserialize,Serialize};

#[derive(Default,Serialize,Deserialize,JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    #[schemars(range(min=0,max=20))]
    lift:u8,
}
impl Parameters for Stand {
    const ID:&str="test-stand";
    const NAME:&str="Test stand";
    const DESCRIPTION:&str="Lift a fixture by up to 20 mm.";
}
impl Stand {
    fn document(&self)->Document{
        let mut d=Document::default();
        for item in &mut d.instances {item.translation[2]+=f64::from(self.lift);}
        d
    }
}
pub fn expand(d:&Design)->Result<Expansion,Vec<Diagnostic>>{
    let document=parameters::decode::<Stand>(&d.parameters).map_err(|e|vec![e])?.document();
    let mut counts=std::collections::BTreeMap::new();
    for item in &document.instances{*counts.entry(item.definition.clone()).or_insert(0)+=1;}
    Ok(Expansion{document,text:format!("{counts:?}"),report:serde_json::json!(counts),key:"stand",prototype:None})
}
#[cfg(feature="kernel")]
impl cad_kit::Build for Stand {
    fn build(&self)->anyhow::Result<cad_kit::Assembly>{self.document().build()}
}
#[test]
fn fork(){
    let mut p=crate::project::Project::new("0".repeat(32),"Test","1".repeat(32),"One",Design::new(&Stand::default())).unwrap();
    p.derive("2".repeat(32),"Copy",crate::project::Kind::Fork).unwrap();
    crate::project::Project::parse(&serde_json::to_vec(&p).unwrap()).unwrap();
}
