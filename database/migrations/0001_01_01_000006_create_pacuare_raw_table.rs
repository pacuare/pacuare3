use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The canonical reserve data, in the app database itself (managed
    // through the data-admin interface on the admin subdomain). Each space
    // provisioning copies this table into the space's own SQLite database.
    // Column order and types mirror the production `pacuare_raw` table.
    tx.schema()
        .create("pacuare_raw", |table| {
            table.text("id");
            table.text("date").nullable();
            table.integer("year").nullable();
            table.text("time").nullable();
            table.double("location").nullable();
            table.text("weather").nullable();
            table.text("turtle").nullable();
            table.text("turtle_species").nullable();
            table.text("turtle_processed").nullable();
            table.text("turtle_activity").nullable();
            table.text("nest_activity").nullable();
            table.text("relocation_reason").nullable();
            table.text("zone").nullable();
            table.text("hour_first_egg").nullable();
            table.text("hour_final_egg").nullable();
            table.text("nest_depth").nullable();
            table.text("nest_loss").nullable();
            table.text("ccw_acc").nullable();
            table.text("ccl_lcc").nullable();
            table.text("turtle_id").nullable();
            table.text("neophyte").nullable();
            table.text("bank_height").nullable();
            table.text("climbed_bank").nullable();
            table.text("injuries").nullable();
            table.text("observations").nullable();
            table.text("hatch_date").nullable();
            table.text("hatch_hour").nullable();
            table.text("exhumation_date").nullable();
            table.text("infertile_eggs").nullable();
            table.text("fertile_eggs").nullable();
            table.text("hatched_eggs").nullable();
            table.text("unhatched_eggs").nullable();
        })
        .await
}
