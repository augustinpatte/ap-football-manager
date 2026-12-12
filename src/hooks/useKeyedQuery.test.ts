import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { useGameStore } from "../store/gameStore";
import { useKeyedQuery } from "./useKeyedQuery";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<T>((ok, no) => {
    resolve = ok;
    reject = no;
  });
  return { promise, resolve, reject };
}

const inCareer = (token: number) =>
  useGameStore.setState({ gameState: { career_token: token } as never });

interface Props {
  id: string | null;
  date: string;
  ask: () => Promise<string>;
}

const render = (first: Props) =>
  renderHook(({ id, date, ask }: Props) => useKeyedQuery(id, date, ask), { initialProps: first });

describe("useKeyedQuery", () => {
  beforeEach(() => {
    inCareer(1);
  });

  /** Given a question and then another before the first answers, when the first answers last,
   *  then its answer never paints the second question. */
  it("drops a late answer to an earlier question", async () => {
    const first = deferred<string>();
    const second = deferred<string>();
    const { result, rerender } = render({ id: "a", date: "d", ask: () => first.promise });
    rerender({ id: "b", date: "d", ask: () => second.promise });
    await act(async () => second.resolve("of b"));
    await act(async () => first.resolve("of a"));
    expect(result.current).toEqual({ data: "of b", status: "ready" });
  });

  /** Given a superseded question failing late, then the current one is not failed. */
  it("ignores a late failure of an earlier question", async () => {
    const first = deferred<string>();
    const second = deferred<string>();
    const { result, rerender } = render({ id: "a", date: "d", ask: () => first.promise });
    rerender({ id: "b", date: "d", ask: () => second.promise });
    await act(async () => second.resolve("of b"));
    await act(async () => first.reject(new Error("late")));
    expect(result.current.status).toBe("ready");
  });

  /** Given an answer on screen, when another career is loaded that has the same club and season,
   *  then that answer is not shown for it, and the question is asked again. */
  it("does not show one career's answer in another", async () => {
    const other = deferred<string>();
    const asks = [() => Promise.resolve("career one"), () => other.promise];
    let next = 0;
    const ask = () => asks[next++]();
    const { result } = render({ id: "a", date: "d", ask });
    await waitFor(() => expect(result.current.data).toBe("career one"));
    act(() => inCareer(2));
    expect(result.current).toEqual({ data: null, status: "loading" });
    await act(async () => other.resolve("career two"));
    expect(result.current.data).toBe("career two");
  });

  /** Given the game date moving, then the same question is asked again and the answer stays on
   *  screen until the new one arrives. */
  it("asks again when the date moves", async () => {
    const later = deferred<string>();
    const { result, rerender } = render({ id: "a", date: "1", ask: () => Promise.resolve("old") });
    await waitFor(() => expect(result.current.data).toBe("old"));
    rerender({ id: "a", date: "2", ask: () => later.promise });
    expect(result.current.data).toBe("old");
    await act(async () => later.resolve("new"));
    expect(result.current.data).toBe("new");
  });

  /** Given no question, then nothing is asked. */
  it("asks nothing without a key", () => {
    let asked = 0;
    const { result } = render({
      id: null,
      date: "d",
      ask: () => {
        asked += 1;
        return Promise.resolve("x");
      },
    });
    expect(asked).toBe(0);
    expect(result.current.status).toBe("loading");
  });

  /** Given a failing backend, then the failure is reported. */
  it("reports a failure", async () => {
    const { result } = render({ id: "a", date: "d", ask: () => Promise.reject(new Error("no")) });
    await waitFor(() => expect(result.current.status).toBe("failed"));
  });
});
