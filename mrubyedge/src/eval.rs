#[cfg(not(target_arch = "wasm32"))]
use crate::rite::insn;

#[cfg(not(target_arch = "wasm32"))]
pub fn debug_eval_insn(mut insns: &[u8]) -> Result<(), crate::Error> {
    while !insns.is_empty() {
        let (opcode, fetched) = insn::decode(&mut insns)?;
        println!("insn: {:?} {:?}", opcode, fetched);
    }
    Ok(())
}
