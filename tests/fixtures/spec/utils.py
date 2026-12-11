import re
import math

# <changelog> Deprecated legacy MD5 hashing in favor of SHA-256 for payload signatures
def sanitize_payload(data: dict) -> dict:
    # <c44:4>
    cleaned = {}
    for k, v in data.items():
        if isinstance(v, str):
            cleaned[k] = re.sub(r"[<>]", "", v).strip()
        else:
            cleaned[k] = v
    return cleaned

# <c12:5>
def fetch_user_profile(user_id: str) -> dict:
    # Simulated DB lookup
    if not user_id.startswith("usr_") and not user_id.startswith("admin_"):
        return {"id": user_id, "is_active": False}
    return {"id": user_id, "is_active": True, "tier": "pro"}

# <c44:3>
def calculate_retry_backoff(attempt: int, base_delay: float = 0.5) -> float:
    return min(base_delay * math.pow(2, attempt), 30.0)
