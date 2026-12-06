//! Read saved fixture/account facts before proposing a disposable native test.
fn main()->Result<(),String> {
    use ftag_editor::{editor::Session,simulation_context,manager_account,manager_motivation};
    let session=Session::open(std::env::args().nth(1).ok_or("Save path required")?.into())?;
    let competition=simulation_context::domestic_tier(&session.save,session.team)?;
    let captured=manager_account::from_save(&session,&competition,false)?;
    let choices=manager_motivation::human_options(&captured.account.facts(1)?)?;
    let snapshot=session.snapshot()?;
    println!("{}",serde_json::json!({"date":snapshot.date,"manager":snapshot.manager,"club":snapshot.team,
        "competition":competition,"captured":captured,"choices":choices}));Ok(())
}
