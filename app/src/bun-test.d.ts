declare module "bun:test" {
  export function test(name: string, run: () => void): void;
  export function expect<T>(actual: T): { toBe(expected: T): void };
}
