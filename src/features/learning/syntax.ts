export interface Snippet {
  id: string;
  title: string;
  when: string;
  code: string;
}

/** Short Java 17+ refreshers for LLD and backend work. Illustrative: each public type lives in its own file. */
export const SYNTAX_SNIPPETS: readonly Snippet[] = [
  {
    id: "record",
    title: "Record as a value object",
    when: "Immutable data with equals, hashCode and toString for free (money, ids, DTOs). Validate in the compact constructor.",
    code: `import java.util.Objects;

public record Money(long amountMinor, String currency) {
    public Money {
        if (amountMinor < 0) throw new IllegalArgumentException("amount must be >= 0");
        Objects.requireNonNull(currency, "currency");
    }

    public Money plus(Money other) {
        if (!currency.equals(other.currency)) throw new IllegalArgumentException("currency mismatch");
        return new Money(Math.addExact(amountMinor, other.amountMinor), currency);
    }
}`,
  },
  {
    id: "enum-state",
    title: "Enum with fields, behaviour and state transitions",
    when: "A closed set of states where each state knows which moves are legal (order, transfer, booking status).",
    code: `public enum TransferStatus {
    PENDING("Pending"), POSTED("Posted"), FAILED("Failed"), REVERSED("Reversed");

    private final String label;

    TransferStatus(String label) { this.label = label; }

    public String label() { return label; }

    public boolean canMoveTo(TransferStatus next) {
        return switch (this) {
            case PENDING -> next == POSTED || next == FAILED;
            case POSTED -> next == REVERSED;
            case FAILED, REVERSED -> false;
        };
    }

    public TransferStatus moveTo(TransferStatus next) {
        if (!canMoveTo(next)) throw new IllegalStateException(this + " -> " + next);
        return next;
    }
}`,
  },
  {
    id: "interface-default",
    title: "Interface with default and static methods",
    when: "A small behaviour contract that callers can compose, with factory helpers next to it.",
    code: `@FunctionalInterface
public interface PricingRule {
    long apply(long amountMinor);

    default PricingRule andThen(PricingRule next) {
        return amount -> next.apply(apply(amount));
    }

    static PricingRule percentOff(int percent) {
        return amount -> amount - amount * percent / 100;
    }
}

// PricingRule rule = PricingRule.percentOff(10).andThen(a -> Math.max(a, 0));`,
  },
  {
    id: "equals-hashcode",
    title: "equals and hashCode",
    when: "Classes used as map keys or in sets. Equal objects must have equal hash codes; compare the same fields in both.",
    code: `import java.util.Objects;

public final class AccountId {
    private final String value;

    public AccountId(String value) {
        this.value = Objects.requireNonNull(value);
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof AccountId other)) return false;
        return value.equals(other.value);
    }

    @Override
    public int hashCode() { return value.hashCode(); }

    @Override
    public String toString() { return "AccountId[" + value + "]"; }
}`,
  },
  {
    id: "builder",
    title: "Builder",
    when: "Objects with several optional or same-typed fields. Validate once in build() so the object is never half-made.",
    code: `public final class TransferRequest {
    private final String from;
    private final String to;
    private final long amountMinor;

    private TransferRequest(Builder b) {
        this.from = b.from;
        this.to = b.to;
        this.amountMinor = b.amountMinor;
    }

    public static Builder builder() { return new Builder(); }

    public static final class Builder {
        private String from;
        private String to;
        private long amountMinor;

        public Builder from(String from) { this.from = from; return this; }
        public Builder to(String to) { this.to = to; return this; }
        public Builder amountMinor(long amountMinor) { this.amountMinor = amountMinor; return this; }

        public TransferRequest build() {
            if (from == null || to == null) throw new IllegalStateException("from and to are required");
            if (amountMinor <= 0) throw new IllegalStateException("amount must be positive");
            return new TransferRequest(this);
        }
    }
}`,
  },
  {
    id: "strategy",
    title: "Strategy pattern",
    when: "One algorithm, several interchangeable rules chosen at runtime (fees, pricing, parking charges). Replaces if/else on a type.",
    code: `public interface FeeStrategy {
    long feeFor(long amountMinor);
}

public final class FlatFee implements FeeStrategy {
    private final long fee;
    public FlatFee(long fee) { this.fee = fee; }
    @Override public long feeFor(long amountMinor) { return fee; }
}

public final class PercentFee implements FeeStrategy {
    private final long basisPoints;
    public PercentFee(long basisPoints) { this.basisPoints = basisPoints; }
    @Override public long feeFor(long amountMinor) { return amountMinor * basisPoints / 10_000; }
}

public final class FeeCalculator {
    private final FeeStrategy strategy;
    public FeeCalculator(FeeStrategy strategy) { this.strategy = strategy; }
    public long total(long amountMinor) { return amountMinor + strategy.feeFor(amountMinor); }
}`,
  },
  {
    id: "sealed",
    title: "Sealed type with records",
    when: "A result that is exactly one of a few shapes (posted or rejected). The compiler knows the full set.",
    code: `public sealed interface TransferResult permits Posted, Rejected {}

public record Posted(String transferId) implements TransferResult {}
public record Rejected(String reason) implements TransferResult {}

static String describe(TransferResult r) {
    if (r instanceof Posted p) return "posted " + p.transferId();
    if (r instanceof Rejected rej) return "rejected: " + rej.reason();
    throw new IllegalStateException("unreachable");
}

// Java 21: switch (r) { case Posted p -> ...; case Rejected x -> ...; }`,
  },
  {
    id: "streams",
    title: "Streams: groupingBy and summingLong",
    when: "Aggregating a list by key (totals per account, counts per status) without hand-written loops.",
    code: `record Txn(String accountId, String type, long amountMinor) {}

Map<String, Long> totalByAccount = txns.stream()
    .collect(Collectors.groupingBy(Txn::accountId, Collectors.summingLong(Txn::amountMinor)));

Map<String, List<Txn>> byType = txns.stream()
    .collect(Collectors.groupingBy(Txn::type));

List<String> topAccounts = totalByAccount.entrySet().stream()
    .sorted(Map.Entry.<String, Long>comparingByValue().reversed())
    .limit(3)
    .map(Map.Entry::getKey)
    .toList();`,
  },
  {
    id: "optional",
    title: "Optional",
    when: "Return type for a lookup that may find nothing. Not for fields or parameters.",
    code: `Optional<Account> found = repository.findById(id);

String name = found.map(Account::name).orElse("unknown");

Account account = found.orElseThrow(() -> new AccountNotFoundException(id));

found.ifPresentOrElse(
    a -> log.info("found {}", a.id()),
    () -> log.warn("missing {}", id));

// Avoid isPresent() followed by get(); map, orElse and orElseThrow say it better.`,
  },
  {
    id: "concurrent-map",
    title: "ConcurrentHashMap and AtomicLong",
    when: "Shared counters or balances touched by many threads without a global lock. Use the atomic map methods, not get-then-put.",
    code: `private final ConcurrentHashMap<String, AtomicLong> hits = new ConcurrentHashMap<>();
private final ConcurrentHashMap<String, Long> balances = new ConcurrentHashMap<>();

public long hit(String key) {
    return hits.computeIfAbsent(key, k -> new AtomicLong()).incrementAndGet();
}

public void credit(String accountId, long delta) {
    balances.merge(accountId, delta, Long::sum); // atomic per key
}

public long totalHits() {
    return hits.values().stream().mapToLong(AtomicLong::get).sum();
}`,
  },
  {
    id: "completable-future",
    title: "ExecutorService and CompletableFuture",
    when: "Run independent calls in parallel, combine the results, and bound the wait. Always shut the pool down.",
    code: `ExecutorService pool = Executors.newFixedThreadPool(4);
try {
    CompletableFuture<Long> balance =
        CompletableFuture.supplyAsync(() -> ledger.balanceOf(accountId), pool);
    CompletableFuture<Long> limit =
        CompletableFuture.supplyAsync(() -> limits.dailyLimit(accountId), pool);

    long available = balance
        .thenCombine(limit, (b, l) -> Math.min(b, l))
        .orTimeout(2, TimeUnit.SECONDS)
        .exceptionally(ex -> 0L)
        .join();
} finally {
    pool.shutdown();
}`,
  },
  {
    id: "exceptions",
    title: "Custom exception hierarchy",
    when: "Domain errors the API layer can map to responses. One base type with a stable error code, small subclasses per case.",
    code: `public abstract class LedgerException extends RuntimeException {
    private final String code;

    protected LedgerException(String code, String message) {
        super(message);
        this.code = code;
    }

    public String code() { return code; }
}

public final class InsufficientFundsException extends LedgerException {
    public InsufficientFundsException(String accountId, long shortfallMinor) {
        super("INSUFFICIENT_FUNDS", "Account " + accountId + " is short by " + shortfallMinor);
    }
}

public final class DuplicateTransferException extends LedgerException {
    public DuplicateTransferException(String idempotencyKey) {
        super("DUPLICATE_TRANSFER", "Transfer already processed: " + idempotencyKey);
    }
}`,
  },
  {
    id: "generics",
    title: "Bounded generic method",
    when: "One method that works for any comparable type, or copies between collections (producer extends, consumer super).",
    code: `public static <T extends Comparable<? super T>> T maxOf(Collection<? extends T> items) {
    Iterator<? extends T> it = items.iterator();
    if (!it.hasNext()) throw new NoSuchElementException("empty collection");
    T best = it.next();
    while (it.hasNext()) {
        T next = it.next();
        if (next.compareTo(best) > 0) best = next;
    }
    return best;
}

// PECS: read from "? extends T", write into "? super T".
public static <T> void copy(List<? super T> dest, List<? extends T> src) {
    dest.addAll(src);
}`,
  },
];
