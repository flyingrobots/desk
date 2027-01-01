import { component, tui } from '../blocks/view.js';
const faces = {
  replying: [
    '(☞ﾟ∀ﾟ)☞', 'ʕ•ᴥ•ʔ', '(づ｡◕‿‿◕｡)づ', '(ᵔᴥᵔ)', 'ฅ^•ﻌ•^ฅ', '▼・ᴥ・▼', '｡◕‿‿◕｡',
    'ლ(•ω •ლ)', '( -_-)旦~', '( ◔ ʖ̯ ◔ )', 'Ꮚ˘ꍓ˘Ꮚ', '( ಠ ͜ʖರೃ)', "('_')┏oo┓('_')",
  ],
  handoff: ['(☞ﾟ∀ﾟ)☞', '(づ ￣ ³￣)づ', '( ͡°❥ ͡°)', '☭ ͜ʖ ☭', '(´༎ຶ ͜ʖ ༎ຶ `)♡'],
  finished: [
    'ᕕ( ᐛ )ᕗ', 'ᕦ(⩾﹏⩽)ᕥ', '(つ◉益◉)つ', 'ᕕ༼ຈل͜ຈ༽ᕗ',
    '(•̀ᴗ•́)و ̑̑', '\\ (•◡•) /', '╰( ⁰ ਊ ⁰ )━☆ﾟ.*･｡ﾟ', '\\m/_(>_<)_\\m/', '(∩ ͡° ͜ʖ ͡°)⊃━☆ﾟ. *',
    '[̲̅$̲̅(̲̅ ͡° ͜ʖ ͡°̲̅)̲̅$̲̅]', '(づ｡◕‿‿◕｡)づ',
  ],
  stopped: ['(¬_¬)', '¯\\_( ͡° ͜ʖ ͡°)_/¯', '◔̯◔'],
  failed: ['ಠ_ಠ', '(ಥ﹏ಥ)', '╥﹏╥', '(✖╭╮✖)', '( ͡ಠ ʖ̯ ͡ಠ)', '(=ಠ ل͟ ಠ=)', 'ლಠ益ಠ)ლ'],
};

export const REACTION_SECONDS = 0.8;

export const agentFaceBlock = component('AgentReaction', 'item', 'Choose the reaction for this speaker and turn.',
  (m, moment: keyof typeof faces, turn: number, id: string, age?: number): string => {
    if (turn % 5 !== 2 || age === undefined || age >= REACTION_SECONDS) return '';
    const choices = faces[moment];
    const face = choices[(Math.floor(turn / 5) + (id === 'agy' ? 1 : 0)) % choices.length] ?? '';
    const label = age < 0.15 || age >= 0.65 ? face : age < 0.28 || age >= 0.52 ? `· ${face} ·` : `✧ ${face} ✧`;
    m.describe({ label, identity: id });
    return label;
  });
export const agentFace = tui(agentFaceBlock);
