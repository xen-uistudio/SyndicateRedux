// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Zeichnet das Stadtviertel im Hintergrund: Blöcke in schräger Ansicht, dazwischen Straßen und vier Agenten.
{
  const W = 34, H = 19, N = 15, parts = [];
  let seed = 1996;
  const random = () => (seed = seed * 16807 % 2147483647) / 2147483647;
  const at = (x, y, z) => `${((x - y) * W + 170).toFixed(1)} ${((x + y) * H + 60 - z).toFixed(1)}`;
  const face = (kind, ...points) => parts.push(`<path class="${kind}" d="M${points.join('L')}Z"/>`);
  for (let s = 0; s < 2 * N - 1; s++) for (let i = Math.max(0, s - N + 1); i <= Math.min(s, N - 1); i++) {
    const x = i - (N - 1) / 2, y = s - i - (N - 1) / 2;
    // vor den Agenten bleibt es flach, damit man sie sieht
    const street = i % 5 === 2 || (s - i) % 5 === 2, tall = 12 + 105 * random() ** 3, high = x > 0 && y > 0 && x + y < 8 ? Math.min(tall, 16) : tall, a = .42;
    if (street || Math.abs(x) + Math.abs(y) < 1.5) continue;
    face('left', at(x - a, y + a, high), at(x + a, y + a, high), at(x + a, y + a, 0), at(x - a, y + a, 0));
    face('right', at(x + a, y - a, high), at(x + a, y + a, high), at(x + a, y + a, 0), at(x + a, y - a, 0));
    face('top', at(x - a, y - a, high), at(x + a, y - a, high), at(x + a, y + a, high), at(x - a, y + a, high));
  }
  parts.push('<ellipse class="scan" cx="170" cy="60" rx="620" ry="346"/>');
  [[0, 0], [-1.2, 0], [0, 1.2], [1.3, 0]].forEach(([x, y], i) => {
    const [px, py] = at(x, y, 0).split(' ').map(Number);
    parts.push(`<g class="agent"><path d="M${px} ${py}l-5-9h10z"/><text x="${px}" y="${py - 13}">${i + 1}</text></g>`);
  });
  document.getElementById('city').innerHTML = parts.join('');
}
