<!-- `v-dark`, ported from resources/views/admin/components/layouts/header/index.html -->
<script>
import { defineComponent } from 'vue'
import { $asset, $request } from '@admin/runtime'

export default defineComponent({
    name: 'VDark',
    data() {
        return {
            isDarkMode: (($request.cookie('dark_mode') ?? 0)),

            logo: `${$asset('images/logo.svg')}`,

            dark_logo: `${$asset('images/dark-logo.svg')}`,
        };
    },

    methods: {
        /**
         * Switch between light and dark mode, remembering the choice in a cookie.
         */
        toggle() {
            this.isDarkMode = parseInt(this.isDarkModeCookie()) ? 0 : 1;

            var expiryDate = new Date();

            expiryDate.setMonth(expiryDate.getMonth() + 1);

            document.cookie = 'dark_mode=' + this.isDarkMode + '; path=/; expires=' + expiryDate.toGMTString();

            document.documentElement.classList.toggle('dark', this.isDarkMode === 1);

            if (this.isDarkMode) {
                this.$emitter.emit('change-theme', 'dark');

                document.getElementById('logo-image').src = this.dark_logo;
            } else {
                this.$emitter.emit('change-theme', 'light');

                document.getElementById('logo-image').src = this.logo;
            }
        },

        /**
         * The value of the dark-mode cookie, or 0 when it is not set.
         */
        isDarkModeCookie() {
            const cookies = document.cookie.split(';');

            for (const cookie of cookies) {
                const [name, value] = cookie.trim().split('=');

                if (name === 'dark_mode') {
                    return value;
                }
            }

            return 0;
        },
    },
})
</script>

<template>
    <div class="flex">
        <span
            class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950"
            :class="[isDarkMode ? 'icon-light' : 'icon-dark']"
            @click="toggle"
        ></span>
    </div>
</template>
