<!-- `v-tabs`, ported from resources/views/admin/components/tabs/index.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VTabs',
    props: ['position'],

    data() {
        return {
            tabs: []
        }
    },

    computed: {
        positionStyles() {
            return [
                `justify-content: ${this.position}`
            ];
        },
    },

    methods: {
        change(selectedTab) {
            this.tabs.forEach(tab => {
                tab.isActive = (tab.title == selectedTab.title);
            });
        },
    },
})
</script>

<template>
    <div>
        <div
            class="flex justify-center gap-4 bg-white dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 pt-2 max-sm:hidden"
            :style="positionStyles"
        >
            <div
                v-for="tab in tabs"
                class="cursor-pointer px-2.5 pb-3.5 text-base font-medium text-gray-300"
                :class="{'border-blue-600 border-b-2 text-blue-600 transition': tab.isActive }"
                @click="change(tab)"
            >
                {{ tab.title }}
            </div>
        </div>

        <div>
            {{ $page.props.slot }}
        </div>
    </div>
</template>
