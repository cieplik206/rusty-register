<!-- `v-code-editor`, ported from resources/views/admin/components/appearance/sections/code-editor.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VCodeEditor',
    props: ['modelValue', 'language', 'sectionId', 'mediaUrl'],

    emits: ['update:modelValue'],

    data() {
        return {
            isUploading: false,
        };
    },

    mounted() {
        this.upgrade();
    },

    beforeUnmount() {
        this.editor?.toTextArea();
    },

    computed: {
        /**
         * Only markup has somewhere to put a picture or a clip.
         */
        allowsMedia() {
            return this.language !== 'css';
        },
    },

    watch: {
        /**
         * Reflect a value the editor did not originate, such as switching to a
         * different section while the drawer stays mounted.
         */
        modelValue(value) {
            if (
                this.editor
                && this.editor.getValue() !== (value ?? '')
            ) {
                this.editor.setValue(value ?? '');
            }
        },
    },

    methods: {
        /**
         * Replace the textarea with CodeMirror. Silently left alone when the cdn
         * did not load, which keeps the textarea usable rather than breaking the
         * whole drawer.
         */
        upgrade() {
            if (typeof CodeMirror === 'undefined') {
                return;
            }

            this.editor = CodeMirror.fromTextArea(this.$refs.area, {
                mode: this.language === 'css' ? 'css' : 'htmlmixed',
                theme: document.documentElement.classList.contains('dark') ? 'ayu-dark' : 'default',
                lineNumbers: true,
                lineWrapping: true,
                autoCloseTags: true,
            });

            this.editor.on('change', () => this.$emit('update:modelValue', this.editor.getValue()));

            /**
             * The drawer animates open, so the editor is measured again once it has
             * its final width.
             */
            this.$nextTick(() => this.editor.refresh());
        },

        /**
         * Upload a picture or a clip and write the markup for it at the cursor.
         */
        insertMedia(event) {
            const file = event.target.files?.[0];

            if (! file) {
                return;
            }

            const payload = new FormData();

            payload.append('file', file);

            this.isUploading = true;

            this.$axios.post(this.mediaUrl.replace('__ID__', this.sectionId), payload)
                .then(response => this.write(this.markupFor(response.data)))
                .catch(error => this.$emitter.emit('add-flash', {
                    type: 'error',
                    message: error.response?.data?.message ?? error.message,
                }))
                .finally(() => {
                    this.isUploading = false;

                    event.target.value = '';
                });
        },

        /**
         * The tag that renders an uploaded file on the storefront.
         */
        markupFor({ ref, type }) {
            const src = ref;

            return type === 'video'
                ? `<video src="${src}" controls playsinline class="w-full"></video>`
                : `<img src="${src}" alt="" class="w-full" />`;
        },

        /**
         * Put markup where the cursor is, or on the end when there is no editor.
         */
        write(markup) {
            if (this.editor) {
                this.editor.replaceSelection(markup);

                this.editor.focus();

                return;
            }

            this.$emit('update:modelValue', `${this.modelValue ?? ''}\n${markup}`);
        },
    },
})
</script>

<template>
            <div class="min-w-0 max-w-full overflow-hidden rounded-md border dark:border-gray-800">
                <!-- Toolbar -->
                <div class="flex items-center justify-between gap-2 border-b bg-gray-50 px-3 py-1.5 dark:border-gray-800 dark:bg-gray-950">
                    <span class="font-mono text-[11px] font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-300">
                        {{ language }}
                    </span>

                    <div class="flex items-center gap-2">
                        <span
                            class="text-xs text-gray-400"
                            v-if="isUploading"
                        >
                            {{ $t('admin::app.appearance.sections.edit.uploading') }}
    </span>

                        <!-- Media is inserted at the cursor, so it lands where the author is typing. -->
                        <label
                            class="flex cursor-pointer items-center gap-1 rounded-sm px-2 py-1 text-xs font-semibold text-blue-600 transition-all hover:bg-blue-50 dark:hover:bg-gray-900"
                            v-if="allowsMedia"
                        >
                            <span class="icon-image text-base"></span>

                            {{ $t('admin::app.appearance.sections.edit.add-media') }}
                            <input
                                type="file"
                                class="hidden"
                                accept="image/*,video/*"
                                :disabled="isUploading"
                                @change="insertMedia"
                            />
                        </label>
                    </div>
                </div>

                <textarea
                    class="w-full border-0 bg-white px-3 py-2.5 font-mono text-xs text-gray-600 dark:bg-gray-900 dark:text-gray-300"
                    rows="12"
                    ref="area"
                    :value="modelValue"
                    @input="$emit('update:modelValue', $event.target.value)"
                ></textarea>
            </div>
</template>
