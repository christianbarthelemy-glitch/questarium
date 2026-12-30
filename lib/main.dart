import 'package:material_ui/material_ui.dart';

import 'ecrans/accueil.dart';
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  runApp(const Questarium());
}

class Questarium extends StatelessWidget {
  const Questarium({super.key});

  static ThemeData _theme(Brightness b) =>
      ThemeData(colorScheme: ColorScheme.fromSeed(seedColor: const Color(0xFF3F6B5C), brightness: b), useMaterial3: true);

  @override
  Widget build(BuildContext context) => MaterialApp(
        title: 'Questarium',
        debugShowCheckedModeBanner: false,
        theme: _theme(Brightness.light),
        darkTheme: _theme(Brightness.dark),
        supportedLocales: const [Locale('fr')],
        localizationsDelegates: GlobalMaterialLocalizations.delegates,
        home: const EcranAccueil(),
      );
}
