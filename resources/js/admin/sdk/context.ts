/** The panel's context for add-on code: translations, routes, the CSRF token, permissions. */
import { $axios, $can, $csrf, $route, $t, panel } from '../runtime'

export const http = $axios

export function useAdmin() {
    return {
        t: $t,
        route: $route,
        csrf: $csrf,
        can: $can,
        /** The signed-in admin, as the server shares it. */
        admin: () => panel().admin,
        locale: () => panel().ui.locale,
    }
}
