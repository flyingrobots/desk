const faces = {
  working: ['ᕕ( ᐛ )ᕗ', 'ᕦ(⩾﹏⩽)ᕥ', '(つ◉益◉)つ', 'ᕕ༼ຈل͜ຈ༽ᕗ', "('_')┏oo┓('_')"],
  queued: ['ლ(•ω •ლ)', '( -_-)旦~', '( ◔ ʖ̯ ◔ )', 'ʕ•ᴥ•ʔ', 'Ꮚ˘ꍓ˘Ꮚ'],
  preparing: ['( ಠ ͜ʖರೃ)', 'ฅ^•ﻌ•^ฅ', '▼・ᴥ・▼', '(ᵔᴥᵔ)', '｡◕‿‿◕｡'],
  replying: ['(☞ﾟ∀ﾟ)☞', 'ʕ•ᴥ•ʔ', '(づ｡◕‿‿◕｡)づ', '(ᵔᴥᵔ)', 'ฅ^•ﻌ•^ฅ', '▼・ᴥ・▼', '｡◕‿‿◕｡'],
  handoff: ['(☞ﾟ∀ﾟ)☞', '(づ ￣ ³￣)づ', '( ͡°❥ ͡°)', '☭ ͜ʖ ☭', '(´༎ຶ ͜ʖ ༎ຶ `)♡'],
  finished: [
    '(•̀ᴗ•́)و ̑̑', '\\ (•◡•) /', '╰( ⁰ ਊ ⁰ )━☆ﾟ.*･｡ﾟ', '\\m/_(>_<)_\\m/', '(∩ ͡° ͜ʖ ͡°)⊃━☆ﾟ. *',
    '[̲̅$̲̅(̲̅ ͡° ͜ʖ ͡°̲̅)̲̅$̲̅]', '(づ｡◕‿‿◕｡)づ',
  ],
  stopped: ['(¬_¬)', '¯\\_( ͡° ͜ʖ ͡°)_/¯', '◔̯◔'],
  failed: ['ಠ_ಠ', '(ಥ﹏ಥ)', '╥﹏╥', '(✖╭╮✖)', '( ͡ಠ ʖ̯ ͡ಠ)', '(=ಠ ل͟ ಠ=)', 'ლಠ益ಠ)ლ'],
};

// Pick once per turn, independently of animation time and streaming output.
export function agentFace(moment: keyof typeof faces, turn: number, id: string): string {
  const choices = faces[moment];
  return choices[(turn + (id === 'agy' ? 1 : 0)) % choices.length] ?? '';
}
