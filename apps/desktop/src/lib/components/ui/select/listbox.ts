export function nextIndex(key: string, current: number, count: number): number | null {
  if (count <= 0) return null;
  switch (key) {
    case 'ArrowDown':
      return Math.min(Math.max(current + 1, 0), count - 1);
    case 'ArrowUp':
      return Math.max(Math.min(current - 1, count - 1), 0);
    case 'Home':
      return 0;
    case 'End':
      return count - 1;
    default:
      return null;
  }
}
