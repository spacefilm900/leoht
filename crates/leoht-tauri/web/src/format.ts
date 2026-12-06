// Numbers as the Mac shows them in the user's language ("2,411").
const numbers = new Intl.NumberFormat();

export function count(n: number): string {
  return numbers.format(n);
}

export function photos(n: number): string {
  return n === 1 ? "1 photo" : `${count(n)} photos`;
}
