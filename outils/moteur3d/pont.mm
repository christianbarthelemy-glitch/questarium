// Le paysage en trois dimensions dans l'application iPad. Godot est une bibliothèque officielle,
// non modifiée : ce pont la démarre, lui donne un écran, et le reprend. Une fois démarré, Godot
// reste prêt jusqu'à la fin de l'application, à l'arrêt quand on ne marche pas.
#import <UIKit/UIKit.h>

// Extraits des en-têtes de Godot 4.7.2 (drivers/apple_embedded), pour n'en prendre que le nécessaire.
@interface GDTViewController : UIViewController
@end
@interface GDTAppDelegateService : NSObject
+ (void)setViewController:(GDTViewController *)viewController;
+ (GDTViewController *)viewController;
@end
extern int apple_embedded_main(int argc, char **argv);

// Godot attend ces deux fonctions de l'application qui l'emporte : nous n'ajoutons aucun module.
void godot_apple_embedded_plugins_initialize() {}
void godot_apple_embedded_plugins_deinitialize() {}

static GDTViewController *vue = nil;
static BOOL demarre = NO;

static UIViewController *devant(void) {
	for (UIScene *s in UIApplication.sharedApplication.connectedScenes) {
		if (![s isKindOfClass:UIWindowScene.class]) {
			continue;
		}
		for (UIWindow *f in ((UIWindowScene *)s).windows) {
			if (f.isKeyWindow) {
				UIViewController *v = f.rootViewController;
				while (v.presentedViewController) {
					v = v.presentedViewController;
				}
				return v;
			}
		}
	}
	return nil;
}

#define PONT extern "C" __attribute__((visibility("default")))

/// Montre le paysage. `arguments` : ceux du programme, séparés par des retours à la ligne.
/// Rend 0, ou un numéro d'erreur. À appeler sur le fil principal.
PONT int paysage_montrer(const char *arguments) {
	if (!demarre) {
		NSMutableArray<NSString *> *l = [NSMutableArray arrayWithObject:NSBundle.mainBundle.executablePath];
		[l addObjectsFromArray:[@(arguments) componentsSeparatedByString:@"\n"]];
		// Godot garde ces textes : on ne les libère pas.
		char **argv = (char **)calloc(l.count + 1, sizeof(char *));
		for (NSUInteger i = 0; i < l.count; i++) {
			argv[i] = strdup(l[i].UTF8String);
		}
		if (apple_embedded_main((int)l.count, argv) != 0) {
			return 1;
		}
		demarre = YES;
		vue = [[GDTViewController alloc] init];
		vue.modalPresentationStyle = UIModalPresentationFullScreen;
		vue.modalTransitionStyle = UIModalTransitionStyleCrossDissolve;
		[GDTAppDelegateService setViewController:vue];
	}
	if (vue.presentingViewController) {
		return 0;
	}
	UIViewController *d = devant();
	if (!d) {
		return 2;
	}
	UIApplication.sharedApplication.idleTimerDisabled = YES;
	[d presentViewController:vue animated:YES completion:nil];
	return 0;
}

/// Revient à l'application ; Godot s'arrête de dessiner mais garde le pays en mémoire.
PONT void paysage_cacher(void) {
	// Godot empêche l'écran de s'éteindre pendant la marche ; ensuite, l'iPad reprend ses habitudes.
	UIApplication.sharedApplication.idleTimerDisabled = NO;
	[vue.presentingViewController dismissViewControllerAnimated:YES completion:nil];
}

PONT int paysage_visible(void) {
	return vue.presentingViewController != nil;
}
