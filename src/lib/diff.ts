export interface DiffPart {
  text: string;
  changed: boolean;
}

function norm(c: string): string {
  return c.toLowerCase();
}

/**
 * Character-level diff via LCS. Returns highlighted parts for both sides.
 * Inputs are short bibliographic fields, so O(n*m) is fine.
 */
export function diffStrings(a: string, b: string): { left: DiffPart[]; right: DiffPart[] } {
  const x = Array.from(a);
  const y = Array.from(b);
  const n = x.length;
  const m = y.length;
  const dp: number[][] = Array.from({ length: n + 1 }, () => new Array(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      dp[i][j] = norm(x[i]) === norm(y[j]) ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }
  const left: DiffPart[] = [];
  const right: DiffPart[] = [];
  const push = (arr: DiffPart[], ch: string, changed: boolean) => {
    const last = arr[arr.length - 1];
    if (last && last.changed === changed) last.text += ch;
    else arr.push({ text: ch, changed });
  };
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (norm(x[i]) === norm(y[j])) {
      push(left, x[i], false);
      push(right, y[j], false);
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      push(left, x[i++], true);
    } else {
      push(right, y[j++], true);
    }
  }
  while (i < n) push(left, x[i++], true);
  while (j < m) push(right, y[j++], true);
  return { left, right };
}
