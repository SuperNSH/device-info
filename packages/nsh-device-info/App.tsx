import { mount, Text, View } from "nsh";

function App() {
  return (
    <View class="flex-1 items-center justify-center">
      <Text class="text-foreground">nsh-device-info</Text>
    </View>
  );
}

mount(App);
