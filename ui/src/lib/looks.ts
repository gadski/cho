// The looks cho can have. A look is a drawing of the head and the shape of the body. Every act works with every look.
export interface Look {
  /** The edge of the head, in a space 48 wide and 46 high, and the soft shade at its lower right. */
  head: string;
  shade: string;
  /** The left ear. The right one mirrors it. */
  ear: readonly [x: number, y: number, r: number];
  /** The left eye patch: centre, half axes and lean. */
  patch: readonly [x: number, y: number, rx: number, ry: number, lean: number];
  /** The left pupil. */
  eye: readonly [x: number, y: number, r: number];
  /** How large the head is on the body, and where the chin is. */
  size: number;
  chin: number;
  /** The sitting body: half its width, and the height of the neck. */
  half: number;
  neck: number;
  /** The body on four legs, against the round one. */
  long: readonly [x: number, y: number];
  /** How thick the lines are. */
  weight: number;
}

export const LOOKS = {
  // The head of the two pictures: a wide circle with large patches.
  round: {
    head: 'M24 5C34.500 5 42 11.500 44.600 21 47.400 32 39.500 42.500 24 42.500S.600 32 3.400 21C6 11.500 13.500 5 24 5Z',
    shade: 'M44.600 21C47.400 32 39.500 42.500 24 42.500c-7.500 0-13.200-2.400-16.800-6.200 5 2.600 11 3.400 17 2.700C36.500 37.600 43.500 31 44.600 21Z',
    ear: [9, 9.5, 6.9], patch: [13.4, 25.2, 6.4, 7.6, 28], eye: [14.4, 25, 3.9],
    size: 0.75, chin: 31.1, half: 12.5, neck: 25, long: [1, 1], weight: 1,
  },
  // Nearly all head, wide and flat, with small eyes, pink cheeks and a leaf on top.
  dumpling: {
    head: 'M24 9.500C38 9.500 47.800 17 47.800 28.500 47.800 38.500 38 43 24 43S.200 38.500 .200 28.500C.200 17 10 9.500 24 9.500Z',
    shade: 'M47.800 28.500C47.800 38.500 38 43 24 43 15 43 8 41.200 4 37.600c7 2.600 14 3 21 2.400C38 39 46 36 47.800 28.500Z',
    ear: [8.5, 12.5, 5.6], patch: [12.4, 27.4, 5.2, 5.6, 14], eye: [13, 27.6, 2.6],
    size: 0.86, chin: 34.5, half: 10.5, neck: 28, long: [0.92, 0.9], weight: 0.85,
  },
  // A soft toy: no dark outline, large ears, button eyes, a muzzle and seams.
  plush: {
    head: 'M24 4.500C36 4.500 44.500 13 44.500 24S36 42.800 24 42.800 3.500 35 3.500 24 12 4.500 24 4.500Z',
    shade: 'M44.500 24C44.500 35 36 42.800 24 42.800 16 42.800 9.800 39.400 6.400 34.200 11 37.800 17 39.400 24 39 34.500 38.400 42.500 33 44.500 24Z',
    ear: [8, 9, 8], patch: [14, 23, 5.8, 7.4, 34], eye: [15, 23.4, 3.1],
    size: 0.76, chin: 31.3, half: 12.8, neck: 25, long: [1, 1.03], weight: 0.8,
  },
  // A cub: fluffy cheeks, a tuft of hair, very large shiny eyes and a scarf.
  cub: {
    head: 'M20 6.500C19.500 4.500 20 2.500 21.500 1 22 2.500 22.800 3.400 23.800 4 24.200 2.200 25.400 .800 27.400 .200 27 2.200 27.400 4.200 28.500 6.300 36 8 41.500 13 43.600 20.500L47.600 23 44.900 26.200 47.800 30 43.800 31.500 45 35.800 40.400 35.900C36.800 40.300 31 42.500 24 42.500S11.200 40.300 7.600 35.900L3 35.800 4.200 31.500 .200 30 3.100 26.200 .400 23 4.400 20.500C6.500 13 12.500 8 20 6.500Z',
    shade: 'M44.900 26.200L47.800 30 43.800 31.500 45 35.800 40.400 35.900C36.800 40.300 31 42.500 24 42.500c-6 0-11-1.600-14.600-4.800 5 1.800 10 2.300 15 1.900C34.500 38.500 42 34 44.900 26.200Z',
    ear: [8.8, 9.8, 6.4], patch: [14, 25, 7.4, 8.2, 24], eye: [14.8, 25, 5],
    size: 0.77, chin: 31, half: 11.8, neck: 26, long: [0.97, 0.97], weight: 0.95,
  },
  // Mostly belly: a small head with heavy cheeks and lids that are always half shut.
  belly: {
    head: 'M24 6C32 6 37.500 10.500 40 18 42 23 45.500 27 45.500 33 45.500 39.500 36 42.500 24 42.500S2.500 39.500 2.500 33C2.500 27 6 23 8 18 10.500 10.500 16 6 24 6Z',
    shade: 'M45.500 33C45.500 39.500 36 42.500 24 42.500 14.500 42.500 6.800 40.700 3.800 37.200 10 39.600 17 40 24 39.500 35 38.700 42.500 37 45.500 33Z',
    ear: [11, 9.3, 5.9], patch: [14.2, 24.4, 6, 7.4, 36], eye: [15.2, 24.6, 3.7],
    size: 0.63, chin: 26.4, half: 17, neck: 19.5, long: [1.08, 1.2], weight: 1.1,
  },
} satisfies Record<string, Look>;
export type LookName = keyof typeof LOOKS;
