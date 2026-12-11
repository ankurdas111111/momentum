//! Reference curriculum + defaults. Seeded with deterministic ids so every device produces the
//! same rows (sync then merges progress instead of duplicating items). Bump SEED_VERSION when
//! content is added; existing rows are never overwritten, so user progress is preserved.

use rusqlite::{params, Connection};
use serde_json::json;

use crate::db::{kv_get, kv_set, KvTable};
use crate::error::AppResult;
use crate::util::{now_ts, stable_id};

const SEED_VERSION: &str = "1";

struct Phase {
    slug: &'static str,
    title: &'static str,
    summary: &'static str,
    milestones: &'static [Milestone],
}

struct Milestone {
    slug: &'static str,
    title: &'static str,
    summary: &'static str,
    target_level: i32,
    deps: &'static [&'static str],
    kind: &'static str,
    items: &'static [(&'static str, &'static str, &'static str, &'static str)], // slug, title, summary, practical task
}

const CURRICULUM: &[Phase] = &[
    Phase {
        slug: "p1-java",
        title: "Java foundations for LLD",
        summary: "The Java you actually write in LLD and Spring code. You already know OOP and collections; this phase makes the syntax automatic.",
        milestones: &[
            Milestone {
                slug: "m1-java-syntax",
                title: "Java syntax for LLD",
                summary: "Write classes, interfaces and value objects without looking anything up.",
                target_level: 3,
                deps: &[],
                kind: "java",
                items: &[
                    ("java-syntax", "Java syntax for backend and LLD", "Packages, access modifiers, static vs instance, var, records, switch expressions.", "Write a Money value class (amount in paise + currency) with a static factory and a record-based DTO."),
                    ("java-classes", "Classes and objects", "State + behaviour, object identity, this, static members.", "Model Wallet with deposit/withdraw that rejects negative amounts."),
                    ("java-constructors", "Constructors", "Overloading, chaining with this(...), builders for many optional fields.", "Add a builder to a PaymentRequest with 3 required and 4 optional fields."),
                    ("java-interfaces", "Interfaces and abstract classes", "Contracts vs shared base behaviour, default methods, when to pick which.", "Define PaymentGateway as an interface with two implementations and an abstract base for retry logic."),
                    ("java-encapsulation", "Encapsulation and inheritance", "Hide state behind behaviour; inherit only for true is-a relationships.", "Refactor a class with public fields into one that protects its invariants."),
                    ("java-polymorphism", "Polymorphism", "Dynamic dispatch, overriding vs overloading, programming to interfaces.", "Route refunds through a list of RefundHandler implementations chosen at runtime."),
                    ("java-enums", "Enums", "Enums with fields, behaviour, switch over enums, EnumMap.", "Model PaymentStatus with allowed transitions encoded in the enum."),
                    ("java-immutability", "Immutability", "final fields, defensive copies, unmodifiable collections, records.", "Make a LedgerEntry immutable and prove a caller cannot mutate its list of tags."),
                    ("java-equals-hashcode", "equals and hashCode", "The contract, why HashMap breaks without it, records do it for you.", "Write a test that fails when equals is overridden without hashCode, then fix it."),
                ],
            },
            Milestone {
                slug: "m1-java-core",
                title: "Collections, generics, errors and concurrency",
                summary: "The library surface every machine-coding round leans on.",
                target_level: 3,
                deps: &["m1-java-syntax"],
                kind: "java",
                items: &[
                    ("java-collections", "Collections", "List/Set/Map/Deque choices, iteration order, complexity.", "Implement an LRU cache with LinkedHashMap and again with a HashMap + doubly linked list."),
                    ("java-generics", "Generics", "Type parameters, bounded types, wildcards (PECS).", "Write a generic Repository<T, ID> with an in-memory implementation."),
                    ("java-exceptions", "Exceptions", "Checked vs unchecked, custom exceptions, try-with-resources.", "Design an exception hierarchy for a transfer service (InsufficientFunds, AccountFrozen, ...)."),
                    ("java-streams", "Streams and lambdas", "map/filter/collect, groupingBy, Optional, method references.", "From a list of transactions, compute total per merchant and the top 3 merchants."),
                    ("java-concurrency", "Basic concurrency", "Threads, ExecutorService, synchronized, ConcurrentHashMap, atomic types.", "Make a balance counter thread-safe and prove it with 1,000 concurrent deposits."),
                ],
            },
            Milestone {
                slug: "m1-design",
                title: "Design principles and patterns",
                summary: "Vocabulary and judgement for LLD rounds.",
                target_level: 3,
                deps: &["m1-java-syntax"],
                kind: "java",
                items: &[
                    ("java-solid", "SOLID principles", "SRP, OCP, LSP, ISP, DIP with concrete violations and fixes.", "Take a 200-line PaymentService and split it along SRP; write down each responsibility."),
                    ("java-composition", "Composition versus inheritance", "Favour composition, delegation, when inheritance is still right.", "Replace an inheritance-based notifier hierarchy with composed channels."),
                    ("java-patterns", "Common design patterns", "Strategy, Factory, Builder, Observer, State, Decorator, Singleton (and its pitfalls).", "Implement payment-method selection with Strategy + Factory and explain why."),
                ],
            },
        ],
    },
    Phase {
        slug: "p2-lld",
        title: "LLD and machine coding",
        summary: "Requirements to running code to a clear explanation, under time pressure.",
        milestones: &[
            Milestone {
                slug: "m2-first-lld",
                title: "First LLDs end to end",
                summary: "Two classic problems taken all the way to tested, independently written code.",
                target_level: 4,
                deps: &["m1-design"],
                kind: "lld",
                items: &[
                    ("lld-parking-lot", "Parking Lot", "Levels, spot types, tickets, pricing strategies.", "Implement park/unpark/fee with pluggable pricing; unit-test full and mixed lots."),
                    ("lld-splitwise", "Splitwise", "Users, groups, expenses, split types, balance simplification.", "Support equal/exact/percent splits and print simplified balances."),
                ],
            },
            Milestone {
                slug: "m2-constraints",
                title: "LLD under real constraints",
                summary: "Problems close to payments work: limits, delivery guarantees, state machines.",
                target_level: 4,
                deps: &["m2-first-lld"],
                kind: "lld",
                items: &[
                    ("lld-rate-limiter", "Rate Limiter", "Token bucket vs sliding window, per-key limits, thread safety.", "Implement a thread-safe token bucket per merchant key with tests for bursts."),
                    ("lld-notification", "Notification System", "Channels, templates, retries, user preferences.", "Send via email/SMS/push behind one interface with retry and preference checks."),
                    ("lld-payment", "Payment Processing System", "Payment state machine, gateways, idempotency, refunds.", "Implement create/authorize/capture/refund with an idempotency key store."),
                ],
            },
            Milestone {
                slug: "m2-speed",
                title: "Machine coding speed",
                summary: "Finish a clean, extensible solution in about 90 minutes.",
                target_level: 4,
                deps: &["m2-constraints"],
                kind: "lld",
                items: &[
                    ("lld-elevator", "Elevator System", "Requests, scheduling strategy, multiple cars, state.", "Timebox 90 minutes: working simulation with a swappable scheduling strategy."),
                    ("lld-inventory", "Inventory Management", "Products, warehouses, reservations, concurrency on stock.", "Timebox 90 minutes: reserve/release/commit stock safely under concurrent orders."),
                ],
            },
        ],
    },
    Phase {
        slug: "p3-spring",
        title: "Spring Boot",
        summary: "Build real services the way Spring teams do. Every topic ends in code you wrote.",
        milestones: &[
            Milestone {
                slug: "m3-core",
                title: "Spring core and REST",
                summary: "From an empty project to a validated, well-structured REST API.",
                target_level: 4,
                deps: &["m1-java-core"],
                kind: "spring",
                items: &[
                    ("spring-fundamentals", "Spring framework fundamentals", "Beans, application context, auto-configuration, starters.", "Create a Boot app and list which auto-configurations activated and why."),
                    ("spring-di", "Dependency injection", "Constructor injection, qualifiers, profiles.", "Inject two PaymentGateway beans and pick one by @Qualifier and by profile."),
                    ("spring-ioc", "IoC container", "Bean lifecycle, scopes, post-processors.", "Log a bean's lifecycle callbacks and explain the order."),
                    ("spring-structure", "Spring Boot project structure", "Layering, packages by feature, config files.", "Lay out the wallet service by feature and justify the package boundaries."),
                    ("spring-rest", "REST APIs", "Controllers, status codes, content negotiation.", "Expose POST /wallets and GET /wallets/{id} with correct status codes."),
                    ("spring-controllers-services", "Controllers and services", "Thin controllers, service layer owns rules.", "Move a business rule out of a controller and unit-test it in the service."),
                    ("spring-dto", "DTOs", "Request/response DTOs vs entities, mapping.", "Add request/response DTOs so no entity leaks through the API."),
                    ("spring-validation", "Validation", "Bean Validation, custom validators.", "Validate transfer requests (positive amount, different accounts) with a custom validator."),
                    ("spring-exceptions", "Exception handling", "@ControllerAdvice, problem details, error codes.", "Return RFC 7807 problem details for domain exceptions."),
                    ("spring-config", "Configuration management", "application.yml, @ConfigurationProperties, profiles, secrets.", "Bind gateway timeouts with @ConfigurationProperties and override per profile."),
                ],
            },
            Milestone {
                slug: "m3-persistence",
                title: "Persistence with JPA",
                summary: "Correct data access: relationships, transactions and pagination.",
                target_level: 4,
                deps: &["m3-core"],
                kind: "spring",
                items: &[
                    ("spring-data-jpa", "Spring Data JPA", "Repositories, derived queries, @Query.", "Write repositories for Wallet and LedgerEntry with one custom query."),
                    ("spring-hibernate", "Hibernate", "Persistence context, dirty checking, lazy loading, N+1.", "Reproduce an N+1 query, then fix it with a fetch join."),
                    ("spring-transactions", "Transactions", "@Transactional propagation, rollback rules, self-invocation trap.", "Show the self-invocation trap in a test, then fix it."),
                    ("spring-relationships", "Entity relationships", "OneToMany/ManyToOne, owning side, cascades.", "Map Wallet 1-N LedgerEntry with the owning side on the entry."),
                    ("spring-pagination", "Pagination", "Pageable, sorting, keyset vs offset.", "Paginate transaction history with keyset pagination on (created_at, id)."),
                    ("spring-sql", "SQL integration", "Native queries, JdbcTemplate, Flyway migrations.", "Add Flyway migrations and one JdbcTemplate report query."),
                ],
            },
            Milestone {
                slug: "m3-quality",
                title: "Testing and security",
                summary: "Prove behaviour with tests; protect the API.",
                target_level: 4,
                deps: &["m3-persistence"],
                kind: "spring",
                items: &[
                    ("spring-unit-tests", "Unit testing", "JUnit 5, Mockito, testing services in isolation.", "Unit-test the transfer service including the insufficient-funds path."),
                    ("spring-integration-tests", "Integration testing", "@SpringBootTest, Testcontainers, MockMvc.", "Run transfer API tests against Postgres in Testcontainers."),
                    ("spring-security", "Spring Security basics", "Filter chain, authentication, method security, JWT.", "Protect the wallet API with JWT auth and per-owner authorization."),
                ],
            },
        ],
    },
    Phase {
        slug: "p4-backend",
        title: "Backend engineering",
        summary: "The concepts behind production systems, explained with payment examples you have seen at work.",
        milestones: &[
            Milestone {
                slug: "m4-data-apis",
                title: "Data and APIs",
                summary: "HTTP, API design and SQL depth.",
                target_level: 4,
                deps: &[],
                kind: "backend",
                items: &[
                    ("be-http", "HTTP fundamentals", "Methods, status codes, headers, keep-alive, caching headers.", "Explain what happens end to end when a merchant calls POST /payments."),
                    ("be-rest-design", "REST API design", "Resources, versioning, pagination, error format, idempotent methods.", "Design the public API for refunds including errors and pagination."),
                    ("be-sql", "SQL", "Joins, aggregation, window functions, CTEs.", "Write a query for daily settlement totals per merchant with a running total."),
                    ("be-indexes", "Database indexes", "B-tree, composite order, covering indexes, when indexes hurt.", "Explain which index serves 'payments by merchant in the last 7 days' and why."),
                    ("be-query-optimization", "Query optimization", "EXPLAIN, seq scans, selectivity, N+1.", "Read an EXPLAIN ANALYZE for a slow report and name the bottleneck."),
                    ("be-isolation", "Transactions and isolation", "ACID, isolation levels, anomalies, locking.", "Show a lost-update on wallet balance and fix it with SELECT ... FOR UPDATE or optimistic locking."),
                ],
            },
            Milestone {
                slug: "m4-reliability",
                title: "Reliability patterns",
                summary: "What keeps money correct when things fail.",
                target_level: 4,
                deps: &["m4-data-apis"],
                kind: "backend",
                items: &[
                    ("be-concurrency", "Concurrency", "Races, locks, optimistic concurrency, deadlocks.", "Explain how two concurrent captures of the same payment are prevented."),
                    ("be-caching", "Caching and Redis", "Cache-aside, TTLs, invalidation, stampede.", "Cache merchant config with cache-aside and describe the invalidation path."),
                    ("be-kafka", "Messaging and Kafka", "Topics, partitions, consumer groups, ordering, at-least-once.", "Design payment-captured events with per-payment ordering and consumer retries."),
                    ("be-idempotency", "Idempotency", "Idempotency keys, dedupe stores, safe retries.", "Implement an idempotency-key filter that returns the original response on replay."),
                    ("be-retries", "Retries", "Backoff with jitter, retry budgets, which errors to retry.", "Write a retry policy for a gateway call and explain what must never be retried."),
                    ("be-rate-limiting", "Rate limiting", "Algorithms, distributed limits, fairness.", "Design per-merchant limits across 10 API pods."),
                ],
            },
            Milestone {
                slug: "m4-systems",
                title: "Distributed systems and operations",
                summary: "Designing and running services in production.",
                target_level: 4,
                deps: &["m4-reliability"],
                kind: "backend",
                items: &[
                    ("be-distributed", "Distributed systems fundamentals", "CAP, consistency models, consensus, outbox pattern.", "Explain why the outbox pattern exists using a payment + event example."),
                    ("be-observability", "Observability", "Traces, metrics, logs, correlation ids.", "Trace one failed payment across services using a request id."),
                    ("be-logging-metrics", "Logging and metrics", "Structured logs, RED/USE metrics, cardinality.", "Define the 5 metrics you would alert on for a payments API."),
                    ("be-reliability", "Reliability", "SLOs, timeouts, circuit breakers, graceful degradation.", "Set an SLO for payment creation and the alert that protects it."),
                    ("be-api-security", "API security", "AuthN/Z, OWASP API top 10, secrets, signing webhooks.", "Design webhook signing and verification for merchants."),
                    ("be-system-design", "System design", "Requirements, estimates, components, trade-offs.", "Design a payment-link service end to end in 45 minutes and record it."),
                ],
            },
            Milestone {
                slug: "m4-capstone",
                title: "Capstone: Wallet and Payment Ledger",
                summary: "A Spring Boot service where correctness and transactional integrity are the point.",
                target_level: 4,
                deps: &["m3-persistence"],
                kind: "capstone",
                items: &[
                    ("cap-users-wallets", "User and wallet management", "Create users and wallets; one wallet per currency.", "API + persistence + tests for creating and fetching wallets."),
                    ("cap-balance", "Wallet balance", "Balance derived from the ledger, never edited directly.", "Compute balance from ledger entries; prove it in tests."),
                    ("cap-transfers", "Money transfers", "Debit/credit pairs, insufficient funds, same-wallet guard.", "Transfer API with double-entry and rollback on any failure."),
                    ("cap-ledger", "Ledger entries", "Immutable, append-only, double-entry.", "Ledger table + invariant check: sum of all entries is zero."),
                    ("cap-history", "Transaction history", "Paginated, filterable history.", "Keyset-paginated history endpoint with filters."),
                    ("cap-idempotency", "Idempotency", "Idempotency keys on every money-moving call.", "Replay the same transfer 10 times; exactly one ledger pair is written."),
                    ("cap-consistency", "Transaction consistency", "Isolation level, locking order, deadlock avoidance.", "Run 100 concurrent transfers between two wallets; balances stay correct."),
                    ("cap-validation", "Validation and error handling", "Request validation and problem-details errors.", "Every error path returns a documented error code."),
                    ("cap-auth", "Authentication", "JWT auth; users only see their wallets.", "Add auth and an authorization test for another user's wallet."),
                    ("cap-tests", "Tests", "Unit + integration with Testcontainers.", "CI runs the suite against Postgres."),
                    ("cap-api-docs", "API documentation", "OpenAPI spec with examples.", "Publish an OpenAPI document with request/response examples."),
                    ("cap-observability", "Observability", "Structured logs, metrics and traces for transfers.", "Add a transfer latency metric and a correlation id in every log line."),
                ],
            },
        ],
    },
    Phase {
        slug: "p5-interview",
        title: "Interview preparation",
        summary: "Readiness measured by what you can demonstrate, not by lessons finished.",
        milestones: &[Milestone {
            slug: "m5-readiness",
            title: "Interview readiness",
            summary: "Each area is ready when you can perform it live, unaided.",
            target_level: 4,
            deps: &["m2-constraints", "m3-quality"],
            kind: "interview",
            items: &[
                ("iv-dsa", "DSA patterns", "Recognise and apply the core patterns in C++.", "Solve two unseen mediums in 45 minutes, talking through the approach."),
                ("iv-lld", "LLD questions", "Requirements to class diagram to code.", "Run a 60-minute LLD mock on a problem you have not practised."),
                ("iv-machine-coding", "Machine coding", "Working, extensible code in 90 minutes.", "Complete a timed machine-coding round and review it the next day."),
                ("iv-java", "Java fundamentals", "Collections internals, concurrency, JVM basics.", "Answer 10 rapid-fire Java questions out loud without notes."),
                ("iv-spring", "Spring Boot questions", "DI, transactions, JPA pitfalls, testing.", "Explain @Transactional pitfalls with an example from your capstone."),
                ("iv-sql", "SQL", "Live query writing and index reasoning.", "Write 3 interview SQL queries live and explain their indexes."),
                ("iv-backend", "Backend concepts", "Idempotency, retries, caching, messaging.", "Explain idempotency and retries with a payments example in 3 minutes."),
                ("iv-system-design", "System design", "Structured design discussion with trade-offs.", "Do a recorded 45-minute design mock and score it."),
                ("iv-project", "Project explanation", "Tell the capstone and production-support story crisply.", "Record a 5-minute walkthrough of the wallet ledger and a production RCA you led."),
                ("iv-mocks", "Mock interview performance", "Repeated mocks with written feedback.", "Complete a mock with a peer and log the feedback as evidence."),
            ],
        }],
    },
];

pub const DSA_PATTERNS: &[&str] = &[
    "Two pointers",
    "Sliding window",
    "Binary search",
    "Hashing",
    "Prefix sums",
    "Stack and queue",
    "Linked lists",
    "Trees",
    "Graphs",
    "Dynamic programming",
    "Greedy",
    "Backtracking",
    "Heaps",
    "Intervals",
];

/// Default schedule template: a 2-hour Normal day (owner requests 2026-12-10/11): 30 min backend / interview
/// topics in the workday; at night one hour on Java and DSA on alternate days, then 30 min of job applications.
/// No review block by default.
pub const DEFAULT_BLOCKS: &[(&str, &str, &str, i32)] = &[
    ("workday", "backend", "Backend engineering or interview topics", 30),
    ("night", "alternate", "Java or DSA (alternate days)", 60),
    ("night", "applications", "Job applications", 30),
];

/// Earlier default templates. Untouched copies are moved to DEFAULT_BLOCKS.
pub const PREVIOUS_DEFAULT_BLOCKS: &[&[(&str, &str, &str, i32)]] = &[
    OLD_DEFAULT_BLOCKS,
    REV5_DEFAULT_BLOCKS,
    REV7_DEFAULT_BLOCKS,
    REV14_DEFAULT_BLOCKS,
    REV15_DEFAULT_BLOCKS,
    REV16_DEFAULT_BLOCKS,
    REV18_DEFAULT_BLOCKS,
];

/// Planner rev 18 (one day only, reverted in rev 19): 30 min DSA nightly + 30 min Java or LLD on alternate days.
pub const REV18_DEFAULT_BLOCKS: &[(&str, &str, &str, i32)] = &[
    ("workday", "backend", "Backend engineering or interview topics", 30),
    ("night", "dsa", "DSA revision", 30),
    ("night", "alternate", "Java or LLD (alternate days)", 30),
    ("night", "applications", "Job applications", 30),
];

/// Planner rev 16: Java 45 and DSA 45 every night.
pub const REV16_DEFAULT_BLOCKS: &[(&str, &str, &str, i32)] = &[
    ("workday", "backend", "Backend engineering or interview topics", 30),
    ("night", "focus", "Java, LLD or implementation", 45),
    ("night", "dsa", "C++ DSA", 45),
];

/// Planner rev 15: Java 1 h, backend 15 min.
pub const REV15_DEFAULT_BLOCKS: &[(&str, &str, &str, i32)] = &[
    ("workday", "backend", "Backend engineering or interview topics", 15),
    ("night", "focus", "Java, LLD or implementation", 60),
    ("night", "dsa", "C++ DSA", 45),
];

/// The first 2-hour default (planner rev 14): DSA split 30 + 30.
pub const REV14_DEFAULT_BLOCKS: &[(&str, &str, &str, i32)] = &[
    ("workday", "dsa", "One DSA problem", 30),
    ("night", "focus", "Java, LLD or implementation", 60),
    ("night", "dsa", "C++ DSA", 30),
];

/// The 2.5-hour default (planner revs 7-13).
pub const REV7_DEFAULT_BLOCKS: &[(&str, &str, &str, i32)] = &[
    ("workday", "dsa", "One DSA problem", 30),
    ("night", "focus", "Java, LLD or implementation", 75),
    ("night", "dsa", "C++ DSA", 45),
];

/// Day sizes: the current default and the earlier one, which an untouched install moves to.
pub const DEFAULT_NORMAL_MINUTES: i32 = 120;
pub const PREVIOUS_NORMAL_MINUTES: i32 = 150;

/// The default from planner rev 5: one workday task plus a 10-min night review.
pub const REV5_DEFAULT_BLOCKS: &[(&str, &str, &str, i32)] = &[
    ("workday", "dsa", "One DSA problem", 30),
    ("night", "focus", "Java, LLD or implementation", 70),
    ("night", "dsa", "C++ DSA", 40),
    ("night", "review", "Review and record progress", 10),
];

/// The first default template (three 20-min workday blocks).
pub const OLD_DEFAULT_BLOCKS: &[(&str, &str, &str, i32)] = &[
    ("workday", "java", "Java fundamentals or syntax", 20),
    ("workday", "dsa", "DSA revision or problem-solving", 20),
    ("workday", "lld", "LLD reading, recall or design thinking", 20),
    ("night", "focus", "Java, LLD or implementation", 70),
    ("night", "dsa", "C++ DSA", 40),
    ("night", "review", "Review and record progress", 10),
];

pub fn seed(conn: &mut Connection) -> AppResult<()> {
    if kv_get(conn, KvTable::Meta, "seed_version")?.as_deref() == Some(SEED_VERSION) {
        return Ok(());
    }
    let tx = conn.transaction()?;
    let now = now_ts();
    for (pi, phase) in CURRICULUM.iter().enumerate() {
        let phase_id = stable_id(&format!("phase:{}", phase.slug));
        tx.execute(
            "INSERT OR IGNORE INTO phases (id, slug, ord, title, summary) VALUES (?1,?2,?3,?4,?5)",
            params![phase_id, phase.slug, pi as i32, phase.title, phase.summary],
        )?;
        for (mi, m) in phase.milestones.iter().enumerate() {
            let mid = stable_id(&format!("milestone:{}", m.slug));
            tx.execute(
                "INSERT OR IGNORE INTO milestones (id, phase_id, slug, ord, title, summary, target_level)
                 VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![mid, phase_id, m.slug, (pi * 10 + mi) as i32, m.title, m.summary, m.target_level],
            )?;
            for (ii, (slug, title, summary, task)) in m.items.iter().enumerate() {
                tx.execute(
                    "INSERT OR IGNORE INTO learning_items
                       (id, kind, milestone_id, slug, title, summary, practical_task, ord, created_at, updated_at)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?9)",
                    params![
                        stable_id(&format!("item:{slug}")),
                        m.kind,
                        mid,
                        slug,
                        title,
                        summary,
                        task,
                        (pi * 1000 + mi * 100 + ii) as i32,
                        now
                    ],
                )?;
            }
        }
    }
    // Dependencies after all milestones exist.
    for phase in CURRICULUM {
        for m in phase.milestones {
            for dep in m.deps {
                tx.execute(
                    "INSERT OR IGNORE INTO milestone_deps (milestone_id, depends_on_id) VALUES (?1, ?2)",
                    params![stable_id(&format!("milestone:{}", m.slug)), stable_id(&format!("milestone:{dep}"))],
                )?;
            }
        }
    }
    // Default schedule template only on a fresh database.
    let blocks: i64 = tx.query_row("SELECT COUNT(*) FROM schedule_blocks", [], |r| r.get(0))?;
    if blocks == 0 {
        for (i, (slot, cat, title, minutes)) in DEFAULT_BLOCKS.iter().enumerate() {
            tx.execute(
                "INSERT INTO schedule_blocks (id, slot, category, title, minutes, ord, created_at, updated_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
                params![stable_id(&format!("block:default:{i}")), slot, cat, title, minutes, i as i32, now],
            )?;
        }
    }
    for (key, value) in default_preferences() {
        tx.execute(
            "INSERT OR IGNORE INTO preferences (key, value) VALUES (?1, ?2)",
            params![key, value.to_string()],
        )?;
    }
    kv_set(&tx, KvTable::Meta, "seed_version", SEED_VERSION)?;
    tx.commit()?;
    Ok(())
}

fn default_preferences() -> Vec<(&'static str, serde_json::Value)> {
    vec![
        (
            "profile",
            json!({
                "name": "",
                "currentRole": "Product Support Engineer",
                "experienceYears": 2,
                "target": "Backend SDE-1 (selective SDE-2 readiness)",
                "backendStack": "Java + Spring Boot",
                "dsaLanguage": "C++"
            }),
        ),
        ("capacity", json!({ "reduced": 60, "minimum": 25, "normal": DEFAULT_NORMAL_MINUTES })),
        ("defaultMode", json!("full")),
        (
            "reminders",
            json!({
                "enabled": true,
                "workdays": [1, 2, 3, 4, 5],
                "workdayStart": "10:00",
                "workdayEnd": "18:30",
                "workdayIntervalMinutes": 150,
                "nightStart": "21:00",
                "nightEnd": "23:30",
                "quietStart": "23:45",
                "quietEnd": "08:00",
                "nearEndAlert": true,
                "minimumAlert": true
            }),
        ),
        ("theme", json!("system")),
        ("closeToTray", json!(true)),
        ("sync", json!({ "url": "", "publishableKey": "" })),
    ]
}

#[cfg(test)]
mod tests {
    use crate::db::Db;

    #[test]
    fn seed_is_idempotent_and_complete() {
        let db = Db::open_in_memory().unwrap();
        db.read(|c| {
            let items: i64 = c.query_row("SELECT COUNT(*) FROM learning_items", [], |r| r.get(0))?;
            let phases: i64 = c.query_row("SELECT COUNT(*) FROM phases", [], |r| r.get(0))?;
            let blocks: i64 = c.query_row("SELECT SUM(minutes) FROM schedule_blocks", [], |r| r.get(0))?;
            let deps: i64 = c.query_row("SELECT COUNT(*) FROM milestone_deps", [], |r| r.get(0))?;
            assert_eq!(phases, 5);
            assert!(items > 60, "items = {items}");
            assert_eq!(blocks, 120);
            assert!(deps >= 10);
            Ok(())
        })
        .unwrap();
        let mut conn = db.lock();
        conn.execute("DELETE FROM meta WHERE key = 'seed_version'", []).unwrap();
        super::seed(&mut conn).unwrap();
        let items: i64 = conn.query_row("SELECT COUNT(*) FROM learning_items", [], |r| r.get(0)).unwrap();
        assert!(items > 60);
    }
}
