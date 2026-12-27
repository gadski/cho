import { expect, test } from 'vitest';
import { sketch, type TextContent } from './pdf-text';

test('shows where words stand', () => {
  const item = (str: string, x: number, y: number) => ({ str, transform: [10, 0, 0, 10, x, y], width: str.length * 5, height: 10 });
  const content = { items: [item('Net', 0, 80), item('Model', 0, 100), item('Error', 60, 100), item('0.12', 60, 81)], styles: {} } as unknown as TextContent;
  expect(sketch(content)).toBe('Model       Error\nNet         0.12');
});
