export function Logo({ className = 'size-7' }: { className?: string }) {
  return (
    <svg className={className} viewBox="0 0 32 32" aria-hidden>
      <defs>
        <linearGradient id="lmp-sunset" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#ff8a5c" />
          <stop offset="1" stopColor="#ff4d7d" />
        </linearGradient>
      </defs>
      <rect width="32" height="32" rx="8" fill="url(#lmp-sunset)" />
      <path d="M10.5 8.5v15h11" fill="none" stroke="#160b09" strokeWidth="3.4" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function Wordmark() {
  return (
    <span className="flex items-center gap-2.5">
      <Logo />
      <span className="text-[15px] font-semibold tracking-tight">
        LeonidaMP <span className="font-normal text-muted">Portal</span>
      </span>
    </span>
  );
}
