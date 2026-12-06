//! JSON-lines adapter for original-bytecode constructor-stage comparisons.
use ftag_editor::{junior_generation as junior,draw_forecast::Generator,roster::Value};
use serde::Deserialize;
use std::io::{self,BufRead};
#[derive(Deserialize)]
#[serde(tag="stage",rename_all="snake_case")]
enum Input {
    Goalkeeper{school:f32,players:Vec<Value>,generator:Generator},
    Birthday{generator:Generator},
    Genius{level:f32,initial:f32,rows:Vec<junior::GeniusRow>,generator:Generator},
}
fn evaluate(input:Input)->Result<serde_json::Value,String> {
    match input {
        Input::Goalkeeper{school,players,generator}=>{
            let request=junior::request_goalkeeper(school,&players)?;
            Ok(serde_json::json!({"result":{"request":request,"raw":[]},"generator":generator}))
        },
        Input::Birthday{mut generator}=>{
            let(birthday,raw)=junior::draw_birthday(&mut generator)?;
            Ok(serde_json::json!({"result":{"birthday":birthday,"raw":raw},"generator":generator}))
        },
        Input::Genius{level,initial,rows,mut generator}=>{
            let result=junior::draw_initial_genius(level,initial,&rows,&mut generator)?;
            Ok(serde_json::json!({"result":result,"generator":generator}))
        },
    }
}
fn main(){for line in io::stdin().lock().lines(){
    let result=line.map_err(|e|e.to_string()).and_then(|s|serde_json::from_str::<Input>(&s).map_err(|e|e.to_string())).and_then(evaluate);
    println!("{}",serde_json::to_string(&result).unwrap());
}}
