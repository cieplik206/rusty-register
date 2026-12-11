<!-- `v-full-page-cache-flush`, ported from resources/views/admin/configuration/custom-views/full-page-cache-flush.html -->
<script>
import { defineComponent } from 'vue'
import { $route, $t } from '@admin/runtime'

export default defineComponent({
    name: 'VFullPageCacheFlush',
    props: ['dependName'],

    data() {
        return {
            isFlushing: false,

            isVisible: true,
        };
    },

    mounted() {
        if (! this.dependName) {
            return;
        }

        const dependElement = document.getElementById(this.dependName);

        if (! dependElement) {
            return;
        }

        dependElement.addEventListener('change', (event) => {
            this.isVisible = event.target.checked;
        });

        dependElement.dispatchEvent(new Event('change'));
    },

    methods: {
        flush() {
            if (this.isFlushing) {
                return;
            }

            this.isFlushing = true;

            this.$axios.post(`${$route('admin.configuration.cache_management.execute')}`, {
                    action: 'clear-page-cache',
                })
                .then((response) => {
                    this.$emitter.emit('add-flash', {
                        type: 'success',
                        message: response.data.message,
                    });
                })
                .catch((error) => {
                    this.$emitter.emit('add-flash', {
                        type: 'error',
                        message: error.response?.data?.message
                            ?? `${$t('admin::app.configuration.index.cache-management.console-unknown-error')}`,
                    });
                })
                .finally(() => {
                    this.isFlushing = false;
                });
        },
    },
})
</script>

<template>
            <div v-if="isVisible">
                <p class="mb-3 text-xs text-gray-600 dark:text-gray-300">
                    {{ $t('admin::app.configuration.index.cache-management.full-page-cache.settings.flush-info') }}
    </p>

                <button
                    type="button"
                    class="cursor-pointer rounded-md border border-red-300 bg-white px-3 py-1.5 text-xs font-semibold text-red-600 transition-all hover:bg-red-600 hover:text-white disabled:cursor-not-allowed disabled:opacity-50 dark:border-red-700 dark:bg-gray-900 dark:text-red-400 dark:hover:bg-red-600 dark:hover:text-white"
                    :disabled="isFlushing"
                    @click="flush"
                >
                    <span
                        class="inline-block h-3 w-3 animate-spin rounded-full border-2 border-current border-t-transparent align-middle"
                        v-if="isFlushing"
                    ></span>

                    {{ $t('admin::app.configuration.index.cache-management.full-page-cache.settings.flush') }}
    </button>
            </div>
</template>
