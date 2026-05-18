// Intentional fixture: a fake AWS access key id sits in mobile source so
// HLT-044-MOBILE-SECRETS fires under MobileSurface::is_mobile_path
// (apps/mobile/ sub-root auto-detected) and HLT-010-SECRET-SPRAWL stays
// silent (non-doubling per sec 6.1).
const AWS_KEY = "AKIAIOSFODNN7EXAMPLE";

export function loginUrl(): string {
  return `https://api.example.com/login?key=${AWS_KEY}`;
}
