import { TouchableOpacity, Text } from 'react-native';

export function CheckoutScreen({ onPay }: { onPay: () => void }) {
  // HLT-051-MOBILE-A11Y: interactive primitive without accessibilityLabel.
  return (
    <TouchableOpacity onPress={onPay}>
      <Text>Pay now</Text>
    </TouchableOpacity>
  );
}
