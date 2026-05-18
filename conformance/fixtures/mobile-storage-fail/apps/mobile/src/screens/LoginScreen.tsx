// Intentional fixture: a credential-named AsyncStorage key sits in mobile
// source so HLT-047-MOBILE-STORAGE fires (looks_like_credential pattern
// classification per docs/decisions/mobile_app_support_plan.md sec 7.1).
// The mobile sub-root auto-detect resolves apps/mobile/ from the
// react-native dependency + checked-in ios/ + android/ dirs.
import AsyncStorage from "@react-native-async-storage/async-storage";

export async function persistLogin(value: string): Promise<void> {
  await AsyncStorage.setItem("user_password", value);
}
