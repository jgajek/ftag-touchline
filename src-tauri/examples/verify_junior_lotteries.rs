//! JSON-lines adapter for independent bytecode/control-flow verification.
use ftag_editor::{junior_generation as junior,draw_forecast::Generator};
use serde::Deserialize;use std::io::{self,BufRead};
#[derive(Deserialize)]
#[serde(tag="stage",rename_all="snake_case")]
enum Input {
    Class{rules:junior::ClassRules,human:bool,generator:Generator},
    Birth{level_range:[f32;2],ages:Vec<junior::WeightedAge>,fixup:Option<junior::Fixup>,generator:Generator},
    FixupAge{range:[f32;2],generator:Generator},
}
fn evaluate(input:Input)->Result<serde_json::Value,String> {
    match input {
        Input::Class{rules,human,mut generator}=>{let result=junior::draw_class(&rules,human,&mut generator)?;Ok(serde_json::json!({"result":result,"generator":generator}))},
        Input::Birth{level_range,ages,fixup,mut generator}=>{let result=junior::draw_birth(level_range,&ages,fixup,&mut generator)?;Ok(serde_json::json!({"result":result,"generator":generator}))},
        Input::FixupAge{range,mut generator}=>{let(age,raw)=junior::draw_fixup_age(range,&mut generator)?;Ok(serde_json::json!({"result":{"age":age,"raw":raw},"generator":generator}))},
    }
}
fn main(){for line in io::stdin().lock().lines(){let result=line.map_err(|e|e.to_string()).and_then(|s|serde_json::from_str::<Input>(&s).map_err(|e|e.to_string())).and_then(evaluate);println!("{}",serde_json::to_string(&result).unwrap());}}
