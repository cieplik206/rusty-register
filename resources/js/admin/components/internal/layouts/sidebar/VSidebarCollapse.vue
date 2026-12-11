<!-- `v-sidebar-collapse`, ported from resources/views/admin/components/layouts/sidebar/index.html -->
<script>
import { defineComponent } from 'vue'
import { $request } from '@admin/runtime'

export default defineComponent({
    name: 'VSidebarCollapse',
    data() {
        return {
            isCollapsed: (($request.cookie('sidebar_collapsed') ?? 0)),
        }
    },

    methods: {
        toggle() {
            this.isCollapsed = parseInt(this.isCollapsedCookie()) ? 0 : 1;

            var expiryDate = new Date();

            expiryDate.setMonth(expiryDate.getMonth() + 1);

            document.cookie = 'sidebar_collapsed=' + this.isCollapsed + '; path=/; expires=' + expiryDate.toGMTString();

            this.$root.$refs.appLayout.classList.toggle('sidebar-collapsed');
        },

        isCollapsedCookie() {
            const cookies = document.cookie.split(';');

            for (const cookie of cookies) {
                const [name, value] = cookie.trim().split('=');

                if (name === 'sidebar_collapsed') {
                    return value;
                }
            }

            return 0;
        },
    },
})
</script>

<template>
    <div
        class="fixed bottom-0 w-full cursor-pointer border-t border-gray-200 bg-white px-4 transition-all duration-300 hover:bg-gray-100 dark:border-gray-800 dark:bg-gray-900 dark:hover:bg-gray-950"
        :class="isCollapsed ? 'max-w-17.5' : 'max-w-67.5'"
        @click="toggle"
    >
        <div class="flex items-center gap-2.5 p-1.5">
            <span
                class="icon-collapse text-2xl transition-all"
                :class="[isCollapsed ? 'ltr:rotate-180 rtl:rotate-0' : 'ltr:rotate-0 rtl:rotate-180']"
            ></span>
        </div>
    </div>
</template>
