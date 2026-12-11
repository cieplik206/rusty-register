<!-- `v-datagrid-export`, ported from resources/views/admin/components/datagrid/export/index.html -->
<script>
import { defineComponent } from 'vue'
import { $t } from '@admin/runtime'

export default defineComponent({
    name: 'VDatagridExport',
    props: ['src'],

    data() {
        return {
            format: 'xls',

            isDownloading: false,

            available: null,

            applied: null,
        };
    },

    mounted() {
        this.registerEvents();
    },

    methods: {
        /**
         * Registers events to update properties and trigger the download process.
         *
         * @returns {void}
         */
        registerEvents() {
            this.$emitter.on('change-datagrid', this.updateProperties);
        },

        /**
         * Updates the available and applied properties with new values.
         *
         * @param {object} data - Object containing available and applied properties.
         * @returns {void}
         */
        updateProperties({ src, available, applied }) {
            if (this.src !== src) {
                return;
            }

            this.available = available;

            this.applied = applied;
        },

        /**
         * Initiates the download process for exporting data.
         *
         * @returns {void}
         */
        download() {
            if (this.isDownloading) {
                return;
            }

            if (! this.available?.records?.length) {
                this.$emitter.emit('add-flash', { type: 'warning', message: `${$t('admin::app.export.no-records')}` });

                this.$refs.exportModal.toggle();
            } else {
                let params = {
                    export: 1,

                    format: this.format,

                    sort: {},

                    filters: {},
                };

                if (
                    this.applied.sort.column &&
                    this.applied.sort.order
                ) {
                    params.sort = this.applied.sort;
                }

                this.applied.filters.columns.forEach(column => {
                    params.filters[column.index] = column.value;
                });

                this.isDownloading = true;

                this.$axios
                    .get(this.src, {
                        params,
                        responseType: 'blob',
                    })
                    .then((response) => {
                        const url = window.URL.createObjectURL(new Blob([response.data]));

                        /**
                         * Extracting filename from content-disposition header.
                         */
                        let filename = `${(Math.random() + 1).toString(36).substring(7)}.${this.format}`;

                        const contentDisposition = response.headers['content-disposition'];

                        if (contentDisposition && contentDisposition.indexOf('attachment') !== -1) {
                            const filenameMatch = contentDisposition.match(/filename[^;=\n]*=((['"]).*?\2|[^;\n]*)/);

                            if (filenameMatch != null && filenameMatch[1]) {
                                filename = filenameMatch[1].replace(/['"]/g, '');
                            }
                        }

                        /**
                         * Link generation.
                         */
                        const link = document.createElement('a');
                        link.href = url;
                        link.setAttribute('download', filename);

                        /**
                         * Adding a link to a document, clicking on the link, and then removing the link.
                         */
                        document.body.appendChild(link);
                        link.click();
                        document.body.removeChild(link);

                        this.isDownloading = false;

                        this.$refs.exportModal.toggle();
                    })
                    .catch(() => {
                        this.isDownloading = false;

                        this.$emitter.emit('add-flash', {
                            type: 'error',
                            message: `${$t('admin::app.components.datagrid.index.action-error')}`,
                        });
                    });
            }
        },
    },
})
</script>

<template>
            <div>
                <Dialog ref="exportModal"><template #toggle>
                        <button class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800">
                            <span class="icon-admin-export text-xl text-gray-600"></span>

                            {{ $t('admin::app.export.export') }}
    </button>
                    </template><template #header>
                        <p class="text-lg font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.export.download') }}
    </p>
                    </template><template #content>
                        <AdminForm action="">
                            <FormField class="mb-0!">
                                <FormControl type="select" name="format" v-model="format">
                                    <option value="csv">
                                        {{ $t('admin::app.export.csv') }}
    </option>

                                    <option value="xls">
                                        {{ $t('admin::app.export.xls') }}
    </option>

                                    <option value="xlsx">
                                        {{ $t('admin::app.export.xlsx') }}
    </option>
                                </FormControl>
    </FormField>
    </AdminForm>
    </template><template #footer>
                        <!-- Save Button -->
                        <Button button-type="button" class="primary-button" :title="$t('admin::app.export.export')" :loading="isDownloading" @click="download" />
    </template>
                    <!-- Modal Toggler -->

                    <!-- Modal Header -->

                    <!-- Modal Content -->

                    <!-- Modal Footer -->

                </Dialog>
    </div>
</template>
