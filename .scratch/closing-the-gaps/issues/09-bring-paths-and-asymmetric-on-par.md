# 09: Paths and asymmetric instances on par with symmetric round trips

**What to build:** Every trick that helps symmetric round trips is checked for paths and asymmetric instances, and adopted where it gains something.

**Blocked by:** 06 (decides what EAX looks like in `solve`)

**Status:** ready-for-agent

- [ ] Every trick has a verdict for paths and for asymmetric instances: already used, adopted, or not possible or not worth it, with the reason.
- [ ] A prototype and a measurement before anything goes into the library, on generated instances. The user decides what is adopted.

## Where to start

From reading the spec and code on 2026-12-28, nothing measured. "?" is not checked.

| Trick | Paths | Asymmetric |
|---|---|---|
| Candidate set, city prices, greedy start, local search, local kicks | used | used in their own form |
| Route kicks | with coordinates | missing |
| Kicks at the worst placed cities | with coordinates | ? |
| Renumbering along a Hilbert curve | with coordinates | needs coordinates |
| Several cores | with coordinates, from 10,000 cities | missing |
| EAX (ticket 06, branch `eax-in-solve`) | missing | missing |

- **Symmetric matrices** are behind too: no route kicks and no EAX. Neither needs coordinates, only costs.
- **EAX for paths:** run it on the round trip with the dummy city or locked edge. Merging subtours must never cut the locked edge.
- **Asymmetric:** reconnecting and merging must not reverse a stretch. See first how much there is to gain: the gate is already at 0 to 0.03% excess at 10 s. `stilt1000` is further off.
- **Paths:** the clustered miss of the gate is ticket 01, not this one.
