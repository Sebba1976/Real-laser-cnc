export function formatRuntime(seconds: number): string {
  if (!Number.isFinite(seconds)) return "—";
  const total=Math.max(1,Math.ceil(seconds));
  return total>=3600?`${Math.floor(total/3600)}h ${Math.floor(total%3600/60)}m` : total>=60?`${Math.floor(total/60)}m ${total%60}s`:`${total}s`;
}
