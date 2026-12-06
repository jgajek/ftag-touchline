//! JSON-lines adapter for original initAgeClass bytecode comparisons.
use ftag_editor::{junior_generation as junior,draw_forecast::Generator};
use serde::Deserialize;
use std::io::{self,BufRead};
#[derive(Deserialize)]
struct Input {input:junior::AgeClassInput,rules:junior::AgeClassRules,generator:Generator}
fn evaluate(input:Input)->Result<serde_json::Value,String> {
    let mut generator=input.generator;
    let result=junior::draw_age_class(&input.input,&input.rules,&mut generator)?;
    Ok(serde_json::json!({"result":result,"generator":generator}))
}
fn main(){for line in io::stdin().lock().lines(){
    let result=line.map_err(|e|e.to_string()).and_then(|s|serde_json::from_str::<Input>(&s).map_err(|e|e.to_string())).and_then(evaluate);
    println!("{}",serde_json::to_string(&result).unwrap());
}}
