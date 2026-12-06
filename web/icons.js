// Crisp 16x16 inline pixel-style SVG icons in classic Windows 98 / IE 5.0 16-color palette.
const svgWrap = (body) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" shape-rendering="crispEdges">${body}</svg>`;

export const ICONS = {
  titlebar: svgWrap(
    `<rect x="2" y="1" width="10" height="14" fill="#FFFFFF" stroke="#000000" stroke-width="1"/>` +
    `<rect x="10" y="1" width="3" height="3" fill="#C0C0C0"/>` +
    `<rect x="4" y="4" width="3" height="3" fill="#000080"/>` +
    `<rect x="8" y="8" width="3" height="3" fill="#CC0000"/>` +
    `<rect x="4" y="10" width="3" height="3" fill="#008000"/>` +
    `<rect x="6" y="6" width="2" height="2" fill="#000000"/>` +
    `<rect x="6" y="9" width="2" height="1" fill="#000000"/>`
  ),

  run: svgWrap(
    `<polygon points="3,2 14,8 3,14" fill="#008000" stroke="#000000" stroke-width="1"/>` +
    `<rect x="4" y="4" width="2" height="3" fill="#00FF00"/>`
  ),

  reset: svgWrap(
    `<rect x="4" y="2" width="8" height="2" fill="#000080"/>` +
    `<rect x="11" y="2" width="2" height="5" fill="#000080"/>` +
    `<polygon points="10,6 15,6 12,9" fill="#000080"/>` +
    `<rect x="4" y="12" width="8" height="2" fill="#008080"/>` +
    `<rect x="3" y="9" width="2" height="5" fill="#008080"/>` +
    `<polygon points="1,10 6,10 3,7" fill="#008080"/>`
  ),

  stop: svgWrap(
    `<polygon points="5,1 11,1 15,5 15,11 11,15 5,15 1,11 1,5" fill="#CC0000" stroke="#000000" stroke-width="1"/>` +
    `<rect x="5" y="5" width="2" height="2" fill="#FFFFFF"/>` +
    `<rect x="9" y="5" width="2" height="2" fill="#FFFFFF"/>` +
    `<rect x="7" y="7" width="2" height="2" fill="#FFFFFF"/>` +
    `<rect x="5" y="9" width="2" height="2" fill="#FFFFFF"/>` +
    `<rect x="9" y="9" width="2" height="2" fill="#FFFFFF"/>`
  ),

  benchmark: svgWrap(
    `<rect x="1" y="1" width="14" height="14" fill="#FFFFFF" stroke="#000000" stroke-width="1"/>` +
    `<rect x="3" y="10" width="2" height="3" fill="#000000"/>` +
    `<rect x="6" y="7" width="2" height="6" fill="#0000AA"/>` +
    `<rect x="9" y="4" width="2" height="9" fill="#008000"/>` +
    `<rect x="12" y="3" width="2" height="10" fill="#CC0000"/>`
  ),

  competition: svgWrap(
    `<rect x="1" y="1" width="14" height="14" fill="#FFFFFF" stroke="#000000" stroke-width="1"/>` +
    `<rect x="2" y="9" width="12" height="5" fill="#0000AA"/>` +
    `<rect x="2" y="5" width="12" height="4" fill="#008000"/>` +
    `<rect x="2" y="2" width="12" height="3" fill="#CC0000"/>` +
    `<rect x="2" y="9" width="12" height="1" fill="#000000"/>` +
    `<rect x="2" y="5" width="12" height="1" fill="#000000"/>`
  ),

  ssa: svgWrap(
    `<rect x="1" y="1" width="14" height="14" fill="#FFFFFF" stroke="#000000" stroke-width="1"/>` +
    `<rect x="2" y="5" width="2" height="1" fill="#808080"/>` +
    `<rect x="6" y="5" width="2" height="1" fill="#808080"/>` +
    `<rect x="10" y="5" width="3" height="1" fill="#808080"/>` +
    `<rect x="2" y="12" width="2" height="2" fill="#0000AA"/>` +
    `<rect x="4" y="8" width="2" height="4" fill="#0000AA"/>` +
    `<rect x="6" y="6" width="4" height="2" fill="#0000AA"/>` +
    `<rect x="10" y="5" width="4" height="2" fill="#0000AA"/>`
  ),

  arrhenius: svgWrap(
    `<rect x="1" y="1" width="14" height="14" fill="#FFFFFF" stroke="#000000" stroke-width="1"/>` +
    `<rect x="3" y="3" width="2" height="2" fill="#CC0000"/>` +
    `<rect x="5" y="5" width="2" height="2" fill="#CC0000"/>` +
    `<rect x="7" y="7" width="2" height="2" fill="#CC0000"/>` +
    `<rect x="9" y="9" width="2" height="2" fill="#CC0000"/>` +
    `<rect x="11" y="11" width="2" height="2" fill="#CC0000"/>` +
    `<rect x="3" y="10" width="2" height="2" fill="#008000"/>` +
    `<rect x="11" y="4" width="2" height="2" fill="#008000"/>`
  ),

  exportCsv: svgWrap(
    `<rect x="2" y="1" width="12" height="14" fill="#000080" stroke="#000000" stroke-width="1"/>` +
    `<rect x="4" y="2" width="8" height="4" fill="#C0C0C0"/>` +
    `<rect x="9" y="2" width="2" height="3" fill="#000080"/>` +
    `<rect x="4" y="8" width="8" height="6" fill="#FFFFFF"/>` +
    `<rect x="5" y="10" width="6" height="1" fill="#000000"/>` +
    `<rect x="5" y="12" width="6" height="1" fill="#808080"/>`
  ),

  savePlot: svgWrap(
    `<rect x="1" y="2" width="14" height="12" fill="#C0C0C0" stroke="#000000" stroke-width="1"/>` +
    `<rect x="3" y="4" width="10" height="8" fill="#008080"/>` +
    `<polygon points="3,11 7,6 10,9 12,7 13,11" fill="#008000"/>` +
    `<rect x="10" y="5" width="2" height="2" fill="#FFFF00"/>`
  ),

  latex: svgWrap(
    `<rect x="2" y="1" width="12" height="14" fill="#FFFFFF" stroke="#000000" stroke-width="1"/>` +
    `<rect x="4" y="3" width="8" height="2" fill="#000000"/>` +
    `<rect x="5" y="5" width="2" height="2" fill="#000000"/>` +
    `<rect x="7" y="7" width="2" height="2" fill="#000000"/>` +
    `<rect x="5" y="9" width="2" height="2" fill="#000000"/>` +
    `<rect x="4" y="11" width="8" height="2" fill="#000000"/>`
  ),

  preset: svgWrap(
    `<rect x="1" y="4" width="14" height="10" fill="#FFFF00" stroke="#000000" stroke-width="1"/>` +
    `<rect x="1" y="2" width="6" height="3" fill="#FFFF00" stroke="#000000" stroke-width="1"/>` +
    `<rect x="2" y="5" width="12" height="2" fill="#FFFFFF"/>`
  ),

  help: svgWrap(
    `<rect x="2" y="1" width="12" height="14" fill="#000080" stroke="#000000" stroke-width="1"/>` +
    `<rect x="6" y="3" width="4" height="2" fill="#FFFF00"/>` +
    `<rect x="9" y="5" width="2" height="2" fill="#FFFF00"/>` +
    `<rect x="7" y="7" width="2" height="2" fill="#FFFF00"/>` +
    `<rect x="7" y="11" width="2" height="2" fill="#FFFF00"/>`
  ),

  throbber: svgWrap(
    `<rect x="1" y="1" width="14" height="14" fill="#000040"/>` +
    `<rect x="4" y="3" width="8" height="10" fill="#1084D0"/>` +
    `<rect x="3" y="5" width="10" height="6" fill="#1084D0"/>` +
    `<rect x="5" y="4" width="3" height="3" fill="#00FF00"/>` +
    `<rect x="9" y="7" width="3" height="3" fill="#00FF00"/>` +
    `<rect x="2" y="7" width="12" height="2" fill="#FFFF00"/>`
  )
};

export function mountIcons(root = document) {
  const slots = root.querySelectorAll("[data-icon]");
  for (const el of slots) {
    const key = el.getAttribute("data-icon");
    if (key && Object.prototype.hasOwnProperty.call(ICONS, key)) {
      el.innerHTML = ICONS[key];
    }
  }
}