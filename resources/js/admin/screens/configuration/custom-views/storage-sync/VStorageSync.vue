<!-- `v-storage-sync`, ported from resources/views/admin/configuration/custom-views/storage-sync.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $t } from '@admin/runtime'

export default defineComponent({
    name: 'VStorageSync',
    props: ['statusEndpoint', 'endpoint', 'dependName', 'dependValue'],

    data() {
        return {
            isChecking: true,

            isSyncing: false,

            isUnreachable: false,

            isVisible: true,

            isIncomplete: (($props().storageSync?.isIncomplete)),

            pending: 0,

            pendingLabel: ($t('admin::app.configuration.index.file-management.general.settings.sync.pending')),

            upToDateLabel: ($t('admin::app.configuration.index.file-management.general.settings.sync.up-to-date')),
        };
    },

    mounted() {
        this.watchDriver();

        if (! this.isIncomplete) {
            this.check();
        }
    },

    methods: {
        /**
         * Follow the driver on screen, so picking one that cannot be copied onto takes
         * the button away before the choice is even saved.
         */
        watchDriver() {
            if (! this.dependName) {
                return;
            }

            document.addEventListener('change', (event) => {
                if (event.target.id !== this.dependName) {
                    return;
                }

                this.isVisible = this.dependValue.split(',').includes(event.target.value);
            });
        },

        /**
         * Count what the configured disk is missing, after the page has rendered so a
         * large store does not wait on it.
         */
        check() {
            this.$axios.get(this.statusEndpoint)
                .then((response) => {
                    this.pending = response.data.pending;

                    this.isUnreachable = response.data.unreachable;
                })
                .finally(() => this.isChecking = false);
        },

        /**
         * Hand the copy to the queue, then count again once it has been taken.
         */
        sync() {
            if (this.isSyncing) {
                return;
            }

            this.isSyncing = true;

            this.$axios.post(this.endpoint)
                .then((response) => {
                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.check();
                })
                .catch((error) => {
                    this.$emitter.emit('add-flash', { type: 'error', message: error.response?.data?.message });
                })
                .finally(() => this.isSyncing = false);
        },
    },
})
</script>

<template>
                <div
                    class="mb-4 flex flex-col gap-2.5"
                    v-if="isVisible"
                >
                    <template v-if="$truthy(($page.props.storageSync?.isIncomplete))">
    <p class="text-sm text-orange-600 dark:text-orange-400">
                            {{ $t('admin::app.configuration.index.file-management.general.settings.incomplete', { 'driver': $t($page.props.storageSync?.chosenTitle) }) }}
    </p>
                    </template><template v-else>
    <div class="flex flex-wrap items-center gap-2.5">
                            <button
                                type="button"
                                class="secondary-button"
                                :disabled="isSyncing || isUnreachable"
                                @click="sync"
                            >
                                <span v-if="! isSyncing">
                                    {{ $t('admin::app.configuration.index.file-management.general.settings.sync.title') }}
    </span>

                                <span v-else>
                                    {{ $t('admin::app.configuration.index.file-management.general.settings.sync.syncing') }}
    </span>
                            </button>

                            <span
                                class="text-sm"
                                :class="pending ? 'text-orange-600 dark:text-orange-400' : 'text-emerald-600 dark:text-emerald-400'"
                                v-if="! isChecking && ! isUnreachable"
                            >
                                {{ pending ? pendingLabel.replace(':count', pending) : upToDateLabel }}
                            </span>
                        </div>

                        <p class="text-xs text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.configuration.index.file-management.general.settings.sync.info') }}
    </p>
                    </template>
    </div>
</template>
