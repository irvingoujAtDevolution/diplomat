pub(super) fn check_status(ret: i32) -> anyhow::Result<()> {
    (ret == 0)
        .then_some(())
        .ok_or_else(|| anyhow::anyhow!("error status code: {ret}"))
}
