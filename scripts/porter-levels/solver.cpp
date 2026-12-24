// Solves Sokoban maps with A* over pushes and reports how much searching each one took.
// stdin:  id TAB cols TAB rows TAB map (row-major: '#' wall, ' ' floor, '.' goal, '$' box, '*' box on goal, '@'/'+' player)
// stdout: id TAB expanded TAB lower-bound TAB pushes ("cell,direction" separated by spaces); unsolved maps are omitted
#include <algorithm>
#include <atomic>
#include <cstdint>
#include <iostream>
#include <mutex>
#include <queue>
#include <sstream>
#include <string>
#include <thread>
#include <unordered_map>
#include <vector>

constexpr int kMaxExpanded = 3000000, kInfinity = 10000;
using State = std::string;  // sorted box cells followed by the lowest cell the player can reach

struct Solver {
  int cols, rows, size, step[4];
  std::string map;
  std::vector<int> goals;
  std::vector<std::vector<int>> distance;  // [goal][cell] pushes with no other boxes
  std::vector<char> dead, box;
  std::vector<int> stamp;
  int stampId = 0;

  bool wall(int c) const { return map[c] == '#'; }
  bool goal(int c) const { return map[c] == '.' || map[c] == '*' || map[c] == '+'; }

  int reach(int from) {
    static thread_local std::vector<int> queue;
    queue.assign(1, from);
    stamp[from] = ++stampId;
    int lowest = from;
    for (size_t i = 0; i < queue.size(); i++) for (int s : step) {
      int next = queue[i] + s;
      if (wall(next) || box[next] || stamp[next] == stampId) continue;
      stamp[next] = stampId; lowest = std::min(lowest, next); queue.push_back(next);
    }
    return lowest;
  }

  /** Cheapest assignment of boxes to goals (Hungarian method). */
  int bound(const State& s) const {
    int n = goals.size();
    std::vector<int> u(n + 1), v(n + 1), p(n + 1), way(n + 1);
    for (int i = 1; i <= n; i++) {
      p[0] = i; int j0 = 0;
      std::vector<int> least(n + 1, 1 << 29); std::vector<char> used(n + 1);
      do {
        used[j0] = 1; int i0 = p[j0], delta = 1 << 29, j1 = 0;
        for (int j = 1; j <= n; j++) if (!used[j]) {
          int cost = distance[j - 1][(uint8_t)s[i0 - 1]] - u[i0] - v[j];
          if (cost < least[j]) { least[j] = cost; way[j] = j0; }
          if (least[j] < delta) { delta = least[j]; j1 = j; }
        }
        for (int j = 0; j <= n; j++) if (used[j]) { u[p[j]] += delta; v[j] -= delta; } else least[j] -= delta;
        j0 = j1;
      } while (p[j0]);
      do { int j1 = way[j0]; p[j0] = p[j1]; j0 = j1; } while (j0);
    }
    return -v[0];
  }

  bool stuckAlong(int c, int s, std::vector<int>& seen) {
    if (wall(c - s) || wall(c + s) || (dead[c - s] && dead[c + s])) return true;
    return (box[c - s] && frozen(c - s, seen)) || (box[c + s] && frozen(c + s, seen));
  }
  bool frozen(int c, std::vector<int>& seen) {
    if (std::find(seen.begin(), seen.end(), c) != seen.end()) return true;
    seen.push_back(c);
    return stuckAlong(c, 1, seen) && stuckAlong(c, cols, seen);
  }
  bool deadlocked(int c) {
    std::vector<int> seen;
    if (!frozen(c, seen)) return false;
    return std::any_of(seen.begin(), seen.end(), [&](int b) { return !goal(b); });
  }

  std::string solve() {
    size = cols * rows;
    if (size > 255) return "";
    step[0] = -cols; step[1] = 1; step[2] = cols; step[3] = -1;
    box.assign(size, 0); stamp.assign(size, 0); dead.assign(size, 1);
    State start; int player = 0;
    for (int c = 0; c < size; c++) {
      if (map[c] == '$' || map[c] == '*') start += (char)c;
      if (map[c] == '@' || map[c] == '+') player = c;
      if (goal(c)) goals.push_back(c);
    }
    for (int g : goals) {
      std::vector<int> d(size, kInfinity), queue{g};
      d[g] = 0;
      for (size_t i = 0; i < queue.size(); i++) for (int s : step) {
        int from = queue[i] + s;
        if (wall(from) || d[from] < kInfinity || wall(from + s)) continue;
        d[from] = d[queue[i]] + 1; queue.push_back(from);
      }
      for (int c = 0; c < size; c++) if (d[c] < kInfinity) dead[c] = 0;
      distance.push_back(d);
    }
    struct Seen { State parent; short cell, direction; int cost; bool closed; };
    std::unordered_map<State, Seen> known;
    using Entry = std::tuple<int, int, State>;
    std::priority_queue<Entry, std::vector<Entry>, std::greater<>> open;
    for (char c : start) box[(uint8_t)c] = 1;
    State first = start + (char)reach(player);
    for (char c : start) box[(uint8_t)c] = 0;
    int lower = bound(first), expanded = 0;
    if (lower == 0 || lower >= kInfinity) return "";
    known[first] = {"", 0, 0, 0, false};
    open.emplace(lower, 0, first);
    while (!open.empty() && expanded < kMaxExpanded) {
      auto [f, negative, state] = open.top(); open.pop();
      Seen& here = known[state];
      if (here.closed) continue;
      here.closed = true;
      int cost = here.cost;
      if (f == cost) {
        std::vector<std::string> pushes;
        for (State at = state; !known[at].parent.empty(); at = known[at].parent)
          pushes.push_back(std::to_string(known[at].cell) + "," + std::to_string(known[at].direction));
        std::ostringstream out;
        out << expanded << '\t' << lower << '\t';
        for (auto it = pushes.rbegin(); it != pushes.rend(); ++it) out << (it == pushes.rbegin() ? "" : " ") << *it;
        return out.str();
      }
      expanded++;
      int n = state.size() - 1;
      for (int i = 0; i < n; i++) box[(uint8_t)state[i]] = 1;
      reach((uint8_t)state[n]);
      std::vector<char> reachable(size);
      for (int c = 0; c < size; c++) reachable[c] = stamp[c] == stampId;
      for (int i = 0; i < n; i++) for (int d = 0; d < 4; d++) {
        int from = (uint8_t)state[i], to = from + step[d];
        if (!reachable[from - step[d]] || wall(to) || box[to] || dead[to]) continue;
        box[from] = 0; box[to] = 1;
        if (!deadlocked(to)) {
          State next = state.substr(0, n);
          next[i] = (char)to;
          std::sort(next.begin(), next.end(), [](char a, char b) { return (uint8_t)a < (uint8_t)b; });
          next += (char)reach(from);
          auto found = known.find(next);
          if (found == known.end() || (!found->second.closed && found->second.cost > cost + 1)) {
            int rest = bound(next);
            if (rest < kInfinity) {
              known[next] = {state, (short)from, (short)d, cost + 1, false};
              open.emplace(cost + 1 + rest, -(cost + 1), next);
            }
          }
        }
        box[from] = 1; box[to] = 0;
      }
      for (int i = 0; i < n; i++) box[(uint8_t)state[i]] = 0;
    }
    return "";
  }
};

int main() {
  std::vector<std::string> lines;
  for (std::string line; std::getline(std::cin, line);) lines.push_back(line);
  std::atomic<size_t> next{0};
  std::mutex output;
  auto work = [&] {
    for (size_t i; (i = next++) < lines.size();) {
      std::istringstream in(lines[i]);
      std::string id, cols, rows;
      Solver solver;
      std::getline(in, id, '\t'); std::getline(in, cols, '\t'); std::getline(in, rows, '\t'); std::getline(in, solver.map);
      solver.cols = std::stoi(cols); solver.rows = std::stoi(rows);
      std::string result = solver.solve();
      if (result.empty()) continue;
      std::lock_guard lock(output);
      std::cout << id << '\t' << result << std::endl;
    }
  };
  std::vector<std::thread> threads;
  for (unsigned i = 0; i < std::max(1u, std::thread::hardware_concurrency() / 2); i++) threads.emplace_back(work);
  for (auto& thread : threads) thread.join();
}
