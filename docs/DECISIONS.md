# Architecture decisions

| Decision | Reason | Revisit when |
|---|---|---|
| Preserve engine and peer domain concepts behind new typed boundaries | Existing tests cover useful room behaviour. The relay and HTTP parser cannot establish identity | Domain parity tests reach the new API |
| Start with Axum and SQLx, transfer business operations to Go individually | A single owner prevents divergent policy and dual writes | Contract, concurrency and migration tests pass for each Go endpoint |
| Reject legacy ledgers and require independent resets | Exposed password material cannot establish trust | Never restore old credential data |
| Self-host LiveKit and TURN | Browser and server interoperability require established media transport | Measured requirements justify another maintained provider |
| Keep content processing optional | Recording and AI require access to plaintext and explicit consent | A separately reviewed endpoint processing design exists |
| Keep validation active during incident hold | Packaging tests are useful while public distribution remains unsafe | Release owner reviews all gates and reintroduces signed publishing in a separate PR |
