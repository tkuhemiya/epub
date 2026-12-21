package app.folio.testsender;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.webkit.MimeTypeMap;

import java.io.File;
import java.io.FileNotFoundException;

/** Serves the fixture EPUB from app cache for VIEW + grant-read (no storage permission). */
public class EpubProvider extends ContentProvider {
    static final String AUTHORITY = "app.folio.testsender.epub";
    private static final String EPUB_NAME = "folio-fixture.epub";

    @Override
    public boolean onCreate() {
        return true;
    }

    static File epubFile(android.content.Context context) {
        return new File(context.getCacheDir(), EPUB_NAME);
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        File f = epubFile(getContext());
        if (!f.isFile()) {
            throw new FileNotFoundException(f.getAbsolutePath());
        }
        int pMode = ParcelFileDescriptor.MODE_READ_ONLY;
        return ParcelFileDescriptor.open(f, pMode);
    }

    @Override
    public String getType(Uri uri) {
        return "application/epub+zip";
    }

    @Override
    public Cursor query(
            Uri uri,
            String[] projection,
            String selection,
            String[] selectionArgs,
            String sortOrder) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        return 0;
    }
}